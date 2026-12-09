// Generates THIRD-PARTY-NOTICES.md: the Rust crates and the production npm packages
// that ship in Shotix, with licence and repository.
//
//   node scripts/notices.mjs          write THIRD-PARTY-NOTICES.md
//   node scripts/notices.mjs --check  exit 1 when the file is out of date
//
// Rust crates come from `cargo metadata`. A crate is listed when it is reachable from
// the workspace's shipped binaries (shotix-app, shotix-cli) through normal or build
// dependency edges; edges that are dev-only are not followed, so test-only crates
// never appear. The workspace's own crates are left out. The metadata covers all
// target platforms, since the app is released for macOS, Windows and Linux.
// npm packages are the production dependencies, as read by license-checker-rseidelsohn.

import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { renderLicences } from './licence-texts.mjs'
import { readProductionPackages } from './npm-licenses.mjs'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const outFile = join(root, 'THIRD-PARTY-NOTICES.md')
const licencesFile = join(root, 'THIRD-PARTY-LICENSES.txt')
const WORKSPACE_CRATES = new Set(['shotix-core', 'shotix-cli', 'shotix-app'])
const ROOTS = ['shotix-app', 'shotix-cli']

function cleanUrl(url) {
  return (url ?? '').replace(/^git\+/, '').replace(/\.git$/, '')
}

function cell(text) {
  return (text || '-').replace(/\|/g, '\\|').replace(/\s+/g, ' ').trim()
}

function rustCrates() {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], {
      cwd: root,
      encoding: 'utf8',
      maxBuffer: 256 * 1024 * 1024,
    }),
  )
  const byId = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]))
  const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]))

  const queue = metadata.packages.filter((pkg) => ROOTS.includes(pkg.name)).map((pkg) => pkg.id)
  const seen = new Set(queue)
  while (queue.length > 0) {
    for (const dep of nodes.get(queue.pop())?.deps ?? []) {
      // kind is null for normal dependencies, "build" or "dev" otherwise.
      if (!dep.dep_kinds.some((kind) => kind.kind !== 'dev') || seen.has(dep.pkg)) continue
      seen.add(dep.pkg)
      queue.push(dep.pkg)
    }
  }

  return [...seen]
    .map((id) => byId.get(id))
    .filter((pkg) => !WORKSPACE_CRATES.has(pkg.name))
    .map((pkg) => ({
      name: pkg.name,
      version: pkg.version,
      license: pkg.license ?? (pkg.license_file ? `see ${pkg.license_file}` : 'unknown'),
      repository: cleanUrl(pkg.repository),
      dir: dirname(pkg.manifest_path),
      licenseFile: pkg.license_file ?? undefined,
    }))
}

async function npmPackages() {
  const packages = await readProductionPackages(root)
  return Object.entries(packages).map(([key, info]) => {
    const at = key.lastIndexOf('@')
    return {
      name: key.slice(0, at),
      version: key.slice(at + 1),
      license: [info.licenses ?? 'unknown'].flat().join(' OR '),
      repository: cleanUrl(info.repository),
      dir: info.path,
    }
  })
}

function table(rows) {
  const sorted = [...rows].sort(
    (a, b) => a.name.localeCompare(b.name, 'en') || a.version.localeCompare(b.version, 'en'),
  )
  return [
    '| Name | Version | Licence | Repository |',
    '|---|---|---|---|',
    ...sorted.map(
      (row) =>
        `| ${cell(row.name)} | ${cell(row.version)} | ${cell(row.license)} | ${cell(row.repository)} |`,
    ),
  ].join('\n')
}

export async function render() {
  const crates = rustCrates()
  const npm = await npmPackages()
  const notices = `# Third-party notices

Shotix is MIT licensed. It includes the third-party software listed below. This file is
generated: run \`npm run notices\` to regenerate it, and do not edit it by hand. The full
licence texts are in THIRD-PARTY-LICENSES.txt.

## Rust crates

${table(crates)}

## npm packages

${table(npm)}
`
  return { notices, licences: renderLicences([...crates, ...npm]) }
}

function stale(file, content) {
  return (existsSync(file) ? readFileSync(file, 'utf8') : '') !== content
}

async function main() {
  const { notices, licences } = await render()
  const files = [
    [outFile, 'THIRD-PARTY-NOTICES.md', notices],
    [licencesFile, 'THIRD-PARTY-LICENSES.txt', licences],
  ]
  if (process.argv.includes('--check')) {
    const staleNames = files.filter(([file, , content]) => stale(file, content)).map(([, name]) => name)
    if (staleNames.length > 0) {
      console.error(`${staleNames.join(' and ')} stale: run npm run notices`)
      process.exit(1)
    }
    console.log('THIRD-PARTY-NOTICES.md and THIRD-PARTY-LICENSES.txt are up to date')
    return
  }
  for (const [file, name, content] of files) {
    writeFileSync(file, content)
    console.log(`wrote ${name}`)
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main()
