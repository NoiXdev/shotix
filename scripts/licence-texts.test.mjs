// @vitest-environment node
import { mkdirSync, mkdtempSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import {
  findLicenceFiles,
  groupTexts,
  resolveIds,
  renderLicences,
  textsFor,
} from './licence-texts.mjs'

function tmp(files) {
  const dir = mkdtempSync(join(tmpdir(), 'licence-texts-'))
  for (const [name, content] of Object.entries(files)) writeFileSync(join(dir, name), content)
  return dir
}

const standard = tmp({ 'MIT.txt': 'MIT standard text\n', 'ISC.txt': 'ISC standard text\n' })

describe('findLicenceFiles', () => {
  it('finds both files of a dual-licensed crate, sorted by name', () => {
    const dir = tmp({ 'LICENSE-MIT': 'mit text', 'LICENSE-APACHE': 'apache text', 'Cargo.toml': 'x' })
    expect(findLicenceFiles(dir).map((f) => f.name)).toEqual(['LICENSE-APACHE', 'LICENSE-MIT'])
  })

  it('finds lower-case and extension variants and NOTICE files', () => {
    const dir = tmp({ license: 'a', 'LICENSE.md': 'b', NOTICE: 'c', 'licensed.txt': 'd' })
    expect(findLicenceFiles(dir).map((f) => f.name)).toEqual(['LICENSE.md', 'NOTICE', 'license'])
  })

  it('ignores directories and takes the declared licence file', () => {
    const dir = tmp({ 'terms.txt': 'custom' })
    mkdirSync(join(dir, 'LICENSES'))
    expect(findLicenceFiles(dir, 'terms.txt').map((f) => f.name)).toEqual(['terms.txt'])
  })
})

describe('findLicenceFiles with a dangling symlink', () => {
  it('skips entries that cannot be stat-ed', () => {
    const dir = tmp({ LICENSE: 'ok' })
    symlinkSync(join(dir, 'missing-target'), join(dir, 'LICENSE-BROKEN'))
    expect(findLicenceFiles(dir).map((f) => f.name)).toEqual(['LICENSE'])
  })
})

describe('resolveIds', () => {
  const has = (id) => ['MIT', 'Apache-2.0', 'LLVM-exception'].includes(id)

  it('lists ids, with exceptions as their own id', () => {
    expect(resolveIds('MIT AND Apache-2.0', has).ids).toEqual(['MIT', 'Apache-2.0'])
    expect(resolveIds('Apache-2.0 WITH LLVM-exception', has).ids).toEqual([
      'Apache-2.0',
      'LLVM-exception',
    ])
    expect(resolveIds('MIT/Apache-2.0', has).ids).toEqual(['MIT', 'Apache-2.0'])
  })

  it('treats OR as a choice: one vendored alternative is enough', () => {
    expect(resolveIds('MIT OR Apache-2.0 OR LGPL-2.1-or-later', has).ids).toEqual([
      'MIT',
      'Apache-2.0',
    ])
  })

  it('rejects a trailing WITH', () => {
    expect(() => resolveIds('Apache-2.0 WITH', has)).toThrow(/WITH/)
  })

  it('is unsatisfiable when an AND side or every OR side is missing', () => {
    expect(resolveIds('MIT AND Weird-1.0', has)).toEqual({ ids: null, missing: ['Weird-1.0'] })
    expect(resolveIds('Weird-1.0 OR Odd-2.0', has).ids).toBeNull()
  })
})

describe('textsFor', () => {
  it('falls back to the standard text with the note line', () => {
    const dir = tmp({ 'Cargo.toml': 'x' })
    const [text] = textsFor({ name: 'a', version: '1', license: 'MIT', dir }, standard)
    expect(text).toBe(
      'No licence file shipped with the package; standard text of MIT.\n\nMIT standard text',
    )
  })

  it('throws naming the package when an id has no vendored text and no file', () => {
    const dir = tmp({})
    expect(() => textsFor({ name: 'odd', version: '2.0.0', license: 'Weird-1.0', dir }, standard)).toThrow(
      /odd 2\.0\.0.*Weird-1\.0/,
    )
  })
})

describe('textsFor with notice-only packages', () => {
  const std = tmp({ 'MIT.txt': 'MIT standard text\n', 'Apache-2.0.txt': 'Apache standard text\n' })

  it('adds the standard texts to a COPYRIGHT-only package', () => {
    const dir = tmp({ 'COPYRIGHT-RUST.txt': 'Copyright the Rust developers' })
    const texts = textsFor({ name: 'r', version: '1', license: 'Apache-2.0/MIT', dir }, std)
    expect(texts).toHaveLength(3)
    expect(texts[0]).toBe('Copyright the Rust developers')
    expect(texts.join('\n')).toContain('standard text of Apache-2.0')
    expect(texts.join('\n')).toContain('standard text of MIT')
  })

  it('does not add standard texts when a LICENSE file exists', () => {
    const dir = tmp({ LICENSE: 'own', NOTICE: 'notice' })
    expect(textsFor({ name: 'r', version: '1', license: 'MIT', dir }, std)).toEqual(['own', 'notice'])
  })

  it('names the component when the expression does not parse', () => {
    const dir = tmp({})
    expect(() =>
      textsFor({ name: 'bad', version: '3.1.0', license: 'MIT WITH', dir }, std),
    ).toThrow(/^bad 3\.1\.0: .*MIT WITH/)
  })
})

describe('groupTexts', () => {
  const a = tmp({ LICENSE: 'same text  \r\n' })
  const b = tmp({ LICENSE: 'same text\n' })
  const c = tmp({ LICENSE: 'other' })
  const components = [
    { name: 'zeta', version: '1.0.0', license: 'MIT', dir: a },
    { name: 'alpha', version: '2.0.0', license: 'MIT', dir: b },
    { name: 'beta', version: '1.0.0', license: 'MIT', dir: c },
  ]

  it('merges identical texts and sorts the package lists', () => {
    const groups = groupTexts(components, standard)
    expect(groups).toHaveLength(2)
    expect(groups[0]).toEqual({ text: 'same text', packages: ['alpha 2.0.0', 'zeta 1.0.0'] })
    expect(groups[1].packages).toEqual(['beta 1.0.0'])
  })

  it('renders deterministically regardless of input order', () => {
    const out = renderLicences(components, standard)
    expect(renderLicences([...components].reverse(), standard)).toBe(out)
    expect(out).toContain('THIRD-PARTY-NOTICES.md')
    expect(out).not.toContain('\r')
  })
})
