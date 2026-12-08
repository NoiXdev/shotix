// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { collectVersions, mismatches } from './check-versions.mjs'

const lock = (entries) =>
  entries.map(([name, version]) => `[[package]]\nname = "${name}"\nversion = "${version}"\n`).join('\n')

const inputs = (overrides = {}) => ({
  packageJson: { version: '1.2.0' },
  packageLock: { version: '1.2.0', packages: { '': { version: '1.2.0' } } },
  tauriConf: { version: '../package.json' },
  cargoPackages: [
    { name: 'shotix-core', version: '1.2.0' },
    { name: 'shotix-app', version: '1.2.0' },
  ],
  cargoLock: lock([
    ['serde', '1.0.0'],
    ['shotix-app', '1.2.0'],
    ['shotix-core', '1.2.0'],
  ]),
  ...overrides,
})

describe('collectVersions', () => {
  it('lists package.json, its lock, every workspace crate and its lock entry', () => {
    expect(collectVersions(inputs())).toEqual([
      { where: 'package.json', version: '1.2.0' },
      { where: 'package-lock.json (version)', version: '1.2.0' },
      { where: 'package-lock.json (packages[""].version)', version: '1.2.0' },
      { where: 'shotix-core (Cargo.toml)', version: '1.2.0' },
      { where: 'shotix-core (Cargo.lock)', version: '1.2.0' },
      { where: 'shotix-app (Cargo.toml)', version: '1.2.0' },
      { where: 'shotix-app (Cargo.lock)', version: '1.2.0' },
    ])
  })

  it('includes tauri.conf.json when it carries a version of its own', () => {
    const found = collectVersions(inputs({ tauriConf: { version: '1.1.0' } }))
    expect(found).toContainEqual({ where: 'src-tauri/tauri.conf.json', version: '1.1.0' })
  })

  it('reports a stale or missing root version in package-lock.json', () => {
    const found = collectVersions(inputs({ packageLock: { version: '1.1.0', packages: {} } }))
    expect(mismatches(found)).toEqual([
      { where: 'package-lock.json (version)', version: '1.1.0' },
      { where: 'package-lock.json (packages[""].version)', version: '(missing)' },
    ])
  })

  it('reports a crate missing from the lock', () => {
    const found = collectVersions(inputs({ cargoLock: lock([['shotix-app', '1.2.0']]) }))
    expect(found).toContainEqual({ where: 'shotix-core (Cargo.lock)', version: '(missing)' })
  })
})

describe('mismatches', () => {
  it('is empty when everything agrees with package.json', () => {
    expect(mismatches(collectVersions(inputs()))).toEqual([])
  })

  it('names every place that disagrees with package.json', () => {
    const found = collectVersions(
      inputs({
        packageJson: { version: '1.3.0' },
        packageLock: { version: '1.3.0', packages: { '': { version: '1.3.0' } } },
        tauriConf: { version: '1.3.0' },
        cargoLock: lock([
          ['shotix-app', '1.3.0'],
          ['shotix-core', '1.3.0'],
        ]),
      }),
    )
    expect(mismatches(found)).toEqual([
      { where: 'shotix-core (Cargo.toml)', version: '1.2.0' },
      { where: 'shotix-app (Cargo.toml)', version: '1.2.0' },
    ])
  })
})
