import { describe, expect, it } from 'vitest'
import { subfolderExample } from './subfolder'

const NOW = new Date(2026, 11, 9, 14, 32, 5)

describe('subfolderExample', () => {
  it('puts the collection name before the time stamp', () => {
    expect(subfolderExample('Shop', NOW)).toBe('Shop 2026-12-09 14-32-05')
  })

  it('is the time stamp alone without a collection', () => {
    expect(subfolderExample(null, NOW)).toBe('2026-12-09 14-32-05')
    expect(subfolderExample('  ', NOW)).toBe('2026-12-09 14-32-05')
  })
})
