// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { isAllowed } from './npm-licenses.mjs'

describe('isAllowed', () => {
  it('accepts allow-listed licences and expressions over them', () => {
    expect(isAllowed('MIT')).toBe(true)
    expect(isAllowed('MIT OR GPL-3.0')).toBe(true)
    expect(isAllowed('(MIT AND Zlib)')).toBe(true)
  })

  it('rejects licences outside the allow-list', () => {
    expect(isAllowed('GPL-3.0')).toBe(false)
    expect(isAllowed('MIT AND GPL-3.0')).toBe(false)
    expect(isAllowed('UNKNOWN')).toBe(false)
    expect(isAllowed('MIT OR')).toBe(false)
  })

  it('accepts an exception only when the pair is allow-listed', () => {
    expect(isAllowed('Apache-2.0 WITH LLVM-exception')).toBe(true)
    expect(isAllowed('(Apache-2.0 WITH LLVM-exception OR MIT)')).toBe(true)
    // An allowed licence does not carry an arbitrary exception with it.
    expect(isAllowed('MIT WITH Classpath-exception-2.0')).toBe(false)
    expect(isAllowed('Apache-2.0 WITH Classpath-exception-2.0')).toBe(false)
    expect(isAllowed('GPL-2.0 WITH Classpath-exception-2.0')).toBe(false)
    expect(isAllowed('Apache-2.0 WITH')).toBe(false)
  })
})
