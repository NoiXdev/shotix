import { afterEach, describe, expect, it, vi } from 'vitest'
import * as api from './api'
import { loadPathStyle, pathStyle } from './platform'

vi.mock('./api')

afterEach(() => {
  pathStyle.value = null
})

describe('pathStyle', () => {
  it('is unknown until the backend names the system', () => {
    expect(pathStyle.value).toBeNull()
  })

  it('follows the system the backend runs on', async () => {
    for (const [os, style] of [
      ['windows', 'windows'],
      ['macos', 'unix'],
      ['linux', 'unix'],
    ] as const) {
      vi.mocked(api.platform).mockResolvedValueOnce(os)
      await loadPathStyle()
      expect(pathStyle.value, os).toBe(style)
    }
  })

  it('stays unknown when the backend cannot say', async () => {
    vi.mocked(api.platform).mockRejectedValueOnce('no backend')
    await loadPathStyle()
    expect(pathStyle.value).toBeNull()
  })
})
