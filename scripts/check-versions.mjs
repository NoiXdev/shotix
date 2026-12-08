// Checks that every place carrying the Shotix version agrees with package.json:
// the root of package-lock.json, each workspace crate (as Cargo resolves it), its Cargo.lock entry, and
// src-tauri/tauri.conf.json when that holds a version of its own rather than a
// path to package.json. The release workflow sets all of them together; a
// mismatch means a hand edit or a bump that missed a file.
//
//   node scripts/check-versions.mjs   exit 1 and name every mismatch

import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')

/** The version of `name` in Cargo.lock text, or undefined. */
function lockVersion(cargoLock, name) {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return cargoLock.match(new RegExp(`^name = "${escaped}"\\nversion = "([^"]+)"`, 'm'))?.[1]
}

/**
 * Every place that carries the version, as `{ where, version }`, package.json first.
 * `cargoPackages` are the workspace members from `cargo metadata --no-deps`.
 */
export function collectVersions({ packageJson, packageLock, tauriConf, cargoPackages, cargoLock }) {
  const found = [
    { where: 'package.json', version: packageJson.version },
    { where: 'package-lock.json (version)', version: packageLock.version ?? '(missing)' },
    {
      where: 'package-lock.json (packages[""].version)',
      version: packageLock.packages?.['']?.version ?? '(missing)',
    },
  ]
  // Tauri reads the version from a file when the value is a path to one.
  if (tauriConf.version !== undefined && !tauriConf.version.endsWith('.json')) {
    found.push({ where: 'src-tauri/tauri.conf.json', version: tauriConf.version })
  }
  for (const pkg of cargoPackages) {
    found.push({ where: `${pkg.name} (Cargo.toml)`, version: pkg.version })
    found.push({
      where: `${pkg.name} (Cargo.lock)`,
      version: lockVersion(cargoLock, pkg.name) ?? '(missing)',
    })
  }
  return found
}

/** The entries that disagree with the first one (package.json). */
export function mismatches(found) {
  const [expected, ...rest] = found
  return rest.filter((entry) => entry.version !== expected.version)
}

function readJson(file) {
  return JSON.parse(readFileSync(join(root, file), 'utf8'))
}

function main() {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--no-deps', '--format-version', '1'], {
      cwd: root,
      encoding: 'utf8',
    }),
  )
  const found = collectVersions({
    packageJson: readJson('package.json'),
    packageLock: readJson('package-lock.json'),
    tauriConf: readJson('src-tauri/tauri.conf.json'),
    cargoPackages: metadata.packages,
    cargoLock: readFileSync(join(root, 'Cargo.lock'), 'utf8'),
  })
  const wrong = mismatches(found)
  if (wrong.length > 0) {
    console.error(`Version mismatch: package.json says ${found[0].version}, but`)
    for (const entry of wrong) console.error(`  ${entry.where} says ${entry.version}`)
    console.error('All of them must carry the same version.')
    process.exit(1)
  }
  console.log(`${found.length} version entries agree: ${found[0].version}`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main()
