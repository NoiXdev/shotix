// @vitest-environment node
// The Windows bundle targets. Tauri merges src-tauri/tauri.windows.conf.json
// over tauri.conf.json on Windows (JSON Merge Patch: an array replaces the
// base value). The MSI bundler rejects versions like 1.1.0-beta.1, which the
// release workflow produces for every alpha, beta or rc; NSIS accepts them.
import { existsSync, readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const tauriDir = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri')

describe('Windows bundle targets', () => {
  it('are the NSIS installer only, so prerelease versions build', () => {
    const file = join(tauriDir, 'tauri.windows.conf.json')
    expect(existsSync(file), 'src-tauri/tauri.windows.conf.json').toBe(true)
    const windows = JSON.parse(readFileSync(file, 'utf8'))
    expect(windows.bundle.targets).toEqual(['nsis'])
  })
})
