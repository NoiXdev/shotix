import { describe, expect, it } from 'vitest'
import { safeName, subfolderExample } from './subfolder'

const NOW = new Date(2026, 11, 9, 14, 32, 5)

describe('subfolderExample', () => {
  it('puts the collection name before the time stamp', () => {
    expect(subfolderExample('Shop', NOW)).toBe('Shop 2026-12-09 14-32-05')
  })

  it('is the time stamp alone without a collection', () => {
    expect(subfolderExample(null, NOW)).toBe('2026-12-09 14-32-05')
    expect(subfolderExample('  ', NOW)).toBe('2026-12-09 14-32-05')
    expect(subfolderExample('..', NOW)).toBe('2026-12-09 14-32-05')
    expect(subfolderExample('/', NOW)).toBe('2026-12-09 14-32-05')
  })

  it('shows the name as the folder gets it', () => {
    expect(subfolderExample('Kunde/Shop', NOW)).toBe('Kunde-Shop 2026-12-09 14-32-05')
  })
})

// The same cases as the core's `jobdir::safe_name` tests.
describe('safeName', () => {
  it('cleans names', () => {
    expect(safeName('Kunde/Shop')).toBe('Kunde-Shop')
    expect(safeName('  a:b  ')).toBe('a-b')
    expect(safeName('..')).toBeNull()
    expect(safeName('  ')).toBeNull()
    expect(safeName('x. ')).toBe('x')
    expect(Array.from(safeName('é'.repeat(100))!)).toHaveLength(80)
    expect(Array.from(safeName('😀'.repeat(100))!)).toHaveLength(80)
    expect(safeName('a/../b')).toBe('a-..-b')
    expect(safeName('a\tb*?"<>|\\c')).toBe('a-b-------c')
  })

  it('strips leading dots and spaces together', () => {
    expect(safeName('. Shop')).toBe('Shop')
    expect(safeName(' . .Shop')).toBe('Shop')
    expect(safeName('Shop . .')).toBe('Shop')
  })

  it('prefixes reserved device names', () => {
    for (const name of ['CON', 'con', 'Prn', 'aux', 'NUL', 'COM1', 'com9', 'LPT1', 'lpt9']) {
      expect(safeName(name)).toBe(`_${name}`)
    }
    expect(safeName('nul.txt')).toBe('_nul.txt')
    expect(safeName('CON .x')).toBe('_CON .x')
    for (const name of ['CONSOLE', 'COM0', 'COM10', 'LPT', 'Shop.CON', 'AUX-1']) {
      expect(safeName(name)).toBe(name)
    }
    const safe = safeName(`con.${'x'.repeat(100)}`)!
    expect(safe.startsWith('_con.')).toBe(true)
    expect(Array.from(safe)).toHaveLength(80)
  })
})
