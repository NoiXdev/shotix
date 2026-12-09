// Full licence texts for THIRD-PARTY-LICENSES.txt. Pure helpers; scripts/notices.mjs
// feeds them the crate and npm components.
//
// Text source per component: the licence files in the package root (LICENSE*, COPYING*,
// NOTICE*, COPYRIGHT*, plus the `license_file` Cargo names). Without any, the SPDX
// standard text of each licence id in the expression, from scripts/licenses/<ID>.txt.

import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

export const LICENSES_DIR = join(dirname(fileURLToPath(import.meta.url)), 'licenses')
const FILE_PATTERN = /^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT)([-._].*)?$/i

/** LF line endings, no trailing whitespace per line, no surrounding blank lines. */
export function normalise(text) {
  return text
    .replace(/\r\n?/g, '\n')
    .split('\n')
    .map((line) => line.trimEnd())
    .join('\n')
    .trim()
}

function compare(a, b) {
  return a < b ? -1 : a > b ? 1 : 0
}

function isFile(path) {
  try {
    return statSync(path).isFile()
  } catch {
    return false // dangling symlink or unreadable entry
  }
}

/** Licence files of a package directory, sorted by name: [{ name, text }]. */
export function findLicenceFiles(dir, licenseFile) {
  const names = new Set()
  if (existsSync(dir)) {
    for (const name of readdirSync(dir)) {
      if (FILE_PATTERN.test(name) && isFile(join(dir, name))) names.add(name)
    }
  }
  if (licenseFile && isFile(join(dir, licenseFile))) names.add(licenseFile)
  return [...names]
    .sort(compare)
    .map((name) => ({ name, text: normalise(readFileSync(join(dir, name), 'utf8')) }))
    .filter((file) => file.text !== '')
}

/**
 * Standard-text ids to include for an SPDX expression. `X WITH exception` yields X and
 * the exception. `A OR B` is a choice: it needs one vendored alternative and includes
 * every vendored one; `A AND B` needs both. Returns { ids, missing }: ids is null when
 * the expression cannot be satisfied from the vendored texts.
 */
export function resolveIds(expression, has) {
  const tokens = expression.replace(/\//g, ' OR ').match(/\(|\)|[^\s()]+/g) ?? []
  let pos = 0
  const missing = []

  function parseOr() {
    const branches = [parseAnd()]
    while (tokens[pos] === 'OR') {
      pos++
      branches.push(parseAnd())
    }
    const ok = branches.filter((ids) => ids !== null)
    return ok.length === 0 ? null : ok.flat()
  }

  function parseAnd() {
    let ids = parseAtom()
    while (tokens[pos] === 'AND') {
      pos++
      const rhs = parseAtom()
      ids = ids === null || rhs === null ? null : [...ids, ...rhs]
    }
    return ids
  }

  function parseAtom() {
    const token = tokens[pos++]
    if (token === undefined || ['AND', 'OR', 'WITH', ')'].includes(token)) {
      throw new Error(`unexpected ${token ?? 'end'}`)
    }
    if (token === '(') {
      const ids = parseOr()
      if (tokens[pos++] !== ')') throw new Error('missing )')
      return ids
    }
    const needed = [token]
    if (tokens[pos] === 'WITH') {
      const exception = tokens[pos + 1]
      if (exception === undefined || ['AND', 'OR', 'WITH', '(', ')'].includes(exception)) {
        throw new Error(`unexpected ${exception ?? 'end'} after WITH`)
      }
      needed.push(exception)
      pos += 2
    }
    const absent = needed.filter((id) => !has(id))
    missing.push(...absent)
    return absent.length === 0 ? needed : null
  }

  const ids = parseOr()
  if (pos !== tokens.length) throw new Error(`unexpected ${tokens[pos]}`)
  return { ids: ids === null ? null : [...new Set(ids)], missing: [...new Set(missing)] }
}

/** Standard texts for an expression; throws naming the component when it cannot be met. */
export function standardTexts(component, licensesDir = LICENSES_DIR) {
  const has = (id) => existsSync(join(licensesDir, `${id}.txt`))
  let resolved
  try {
    resolved = resolveIds(component.license, has)
  } catch (error) {
    throw new Error(
      `${component.name} ${component.version}: cannot parse licence expression ` +
        `"${component.license}": ${error.message}`,
      { cause: error },
    )
  }
  const { ids, missing } = resolved
  if (ids === null) {
    throw new Error(
      `${component.name} ${component.version}: no licence file shipped and no vendored text for ` +
        `${missing.join(', ')} (add scripts/licenses/<ID>.txt)`,
    )
  }
  return ids.map(
    (id) =>
      `No licence file shipped with the package; standard text of ${id}.\n\n` +
      normalise(readFileSync(join(licensesDir, `${id}.txt`), 'utf8')),
  )
}

/**
 * All distinct texts of a component: its own files, plus the standard texts when none
 * of those is a licence file proper (LICEN*, COPYING* or the declared licence file),
 * e.g. a package that ships only a NOTICE or COPYRIGHT file.
 */
export function textsFor(component, licensesDir = LICENSES_DIR) {
  const files = findLicenceFiles(component.dir, component.licenseFile)
  const hasLicenceFile = files.some(
    (file) => /^(LICEN|COPYING)/i.test(file.name) || file.name === component.licenseFile,
  )
  const texts = [
    ...files.map((file) => file.text),
    ...(hasLicenceFile ? [] : standardTexts(component, licensesDir)),
  ]
  return [...new Set(texts)]
}

/** Groups identical texts: [{ text, packages: ['name version', ...] }], fully sorted. */
export function groupTexts(components, licensesDir = LICENSES_DIR) {
  const groups = new Map()
  for (const component of components) {
    const label = `${component.name} ${component.version}`
    for (const text of textsFor(component, licensesDir)) {
      if (!groups.has(text)) groups.set(text, new Set())
      groups.get(text).add(label)
    }
  }
  return [...groups]
    .map(([text, packages]) => ({ text, packages: [...packages].sort(compare) }))
    .sort((a, b) => compare(a.packages[0], b.packages[0]) || compare(a.text, b.text))
}

const RULE = '='.repeat(78)

export function renderLicences(components, licensesDir = LICENSES_DIR) {
  const groups = groupTexts(components, licensesDir)
  const header = `Third-party licence texts

Shotix is MIT licensed. This file holds the full licence texts of the third-party
software it includes. Each text appears once, headed by the packages it applies to.
The packages, versions and licences are listed in THIRD-PARTY-NOTICES.md.

This file is generated: run \`npm run notices\` to regenerate it, and do not edit it by hand.
`
  const body = groups.map(
    (group) => `${RULE}\n${group.packages.join('\n')}\n${RULE}\n\n${group.text}\n`,
  )
  return [header, ...body].join('\n')
}
