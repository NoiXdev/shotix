// Licence gate for the npm side: fails when a production dependency is licensed
// outside the allow-list. The Cargo side is gated by `cargo deny` (see deny.toml);
// keep both lists in step.
//
// Scope: production dependencies only, by design. They are what ships in the app
// and what THIRD-PARTY-NOTICES.md covers. Dev-only tooling is outside the gate; the
// BlueOak-1.0.0 and MPL-2.0 licences that appear there (for example lightningcss
// under Tailwind) are accepted. If a production dependency ever carries MPL-2.0 it
// passes, because MPL-2.0 is on the list.

import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

// The package is CommonJS only.
const checker = createRequire(import.meta.url)('license-checker-rseidelsohn')

// SPDX identifiers, matching the allow-list in deny.toml.
export const ALLOWED = new Set([
  'MIT',
  'Apache-2.0',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'Zlib',
  'Unicode-3.0',
  'Unicode-DFS-2016',
  '0BSD',
  'CC0-1.0',
  'BSL-1.0',
  'MPL-2.0',
  // why: permissive data licence used for CA certificate data.
  'CDLA-Permissive-2.0',
])

// `X WITH exception` pairs, matching deny.toml. An exception changes the terms of
// the licence it is attached to, so each pair is allowed on its own: an allowed X
// does not carry an arbitrary exception with it.
export const ALLOWED_WITH = new Set(['Apache-2.0 WITH LLVM-exception'])

/** Production dependencies of this package (the root package itself is excluded). */
export function readProductionPackages(start = process.cwd()) {
  return new Promise((resolve, reject) => {
    checker.init({ start, production: true, excludePrivatePackages: true }, (err, packages) => {
      if (err) reject(err)
      else resolve(packages)
    })
  })
}

/**
 * Whether an SPDX expression is covered by the allow-list: `A OR B` needs one
 * allowed side, `A AND B` needs both, `X WITH exception` must be in ALLOWED_WITH.
 * An unparsable expression is not allowed.
 */
export function isAllowed(expression) {
  const tokens = expression.match(/\(|\)|[^\s()]+/g) ?? []
  let pos = 0

  function parseOr() {
    let ok = parseAnd()
    while (tokens[pos] === 'OR') {
      pos++
      const rhs = parseAnd()
      ok = ok || rhs
    }
    return ok
  }

  function parseAnd() {
    let ok = parseAtom()
    while (tokens[pos] === 'AND') {
      pos++
      const rhs = parseAtom()
      ok = ok && rhs
    }
    return ok
  }

  function parseAtom() {
    const token = tokens[pos++]
    if (token === undefined) throw new Error('unexpected end')
    if (token === '(') {
      const ok = parseOr()
      if (tokens[pos++] !== ')') throw new Error('missing )')
      return ok
    }
    if (token === ')' || token === 'AND' || token === 'OR' || token === 'WITH') {
      throw new Error(`unexpected ${token}`)
    }
    if (tokens[pos] === 'WITH') {
      const exception = tokens[pos + 1]
      pos += 2
      return exception !== undefined && ALLOWED_WITH.has(`${token} WITH ${exception}`)
    }
    return ALLOWED.has(token)
  }

  try {
    const ok = parseOr()
    return pos === tokens.length && ok
  } catch {
    return false
  }
}

async function main() {
  const packages = await readProductionPackages()
  const failures = []
  for (const [name, info] of Object.entries(packages)) {
    // license-checker may report several licences as an array and marks guesses with `*`.
    const expression = [info.licenses ?? 'UNKNOWN'].flat().join(' OR ')
    if (expression.includes('*') || !isAllowed(expression)) failures.push(`${name}: ${expression}`)
  }
  if (failures.length > 0) {
    console.error('Production npm dependencies outside the licence allow-list:')
    for (const line of failures) console.error(`  ${line}`)
    process.exit(1)
  }
  console.log(`${Object.keys(packages).length} production npm dependencies, all licences allowed`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main()
