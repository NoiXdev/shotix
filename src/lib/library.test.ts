import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import fullPaths from '../../src-tauri/tests/fixtures/full-paths.json'
import * as api from './api'
import {
  addSizeChip,
  deleteCollection,
  deletePreset,
  duplicateCollection,
  effectiveSettings,
  formatCookies,
  isFullPath,
  isModified,
  parseCookieList,
  removeSizeChip,
  renameCollection,
  saveCollection,
  savePreset,
  selectCollection,
  selectPreset,
  shownSizes,
  splitHide,
} from './library'
import type { Library, LoadOutcome, Settings } from './types'
import { createLibrary } from './useLibrary'

vi.mock('./api', () => ({
  loadLibrary: vi.fn(),
  saveLibrary: vi.fn(),
}))

function settings(over: Partial<Settings> = {}): Settings {
  return {
    sizes: ['1520x949', '390x774'],
    themes: ['light', 'dark'],
    dpr: 1,
    mobile: true,
    hide: [],
    cookies: [],
    storageThemeKey: null,
    wait: 0,
    timeout: 60000,
    out: '/pics/Shotix',
    subfolder: false,
    ...over,
  }
}

function library(): Library {
  return {
    schema: 1,
    presets: [
      { id: 'standard', name: 'Standard', settings: settings() },
      { id: 'p2', name: 'Two', settings: settings({ dpr: 2, hide: ['#chat'] }) },
    ],
    collections: [
      {
        id: 'linked',
        name: 'Linked',
        urls: ['https://a.test/', 'https://b.test/'],
        settings: null,
        presetId: 'p2',
      },
      {
        id: 'own',
        name: 'Own',
        urls: ['https://c.test/'],
        settings: settings({ wait: 500 }),
        presetId: null,
      },
    ],
    sizeChips: ['1520x949', '390x774', '1920x1080'],
    working: {
      collectionId: null,
      presetId: 'standard',
      urls: '',
      settings: settings(),
    },
    language: null,
    updateCheck: true,
    alwaysOnTop: false,
    dismissedUpdate: null,
    browser: { mode: 'builtin' },
  }
}

describe('effectiveSettings', () => {
  it('prefers own settings, then the linked preset, then the first preset', () => {
    const lib = library()
    expect(effectiveSettings(lib, lib.collections[1])).toEqual(settings({ wait: 500 }))
    expect(effectiveSettings(lib, lib.collections[0])).toEqual(lib.presets[1].settings)
    const missing = { ...lib.collections[0], presetId: 'missing' }
    expect(effectiveSettings(lib, missing)).toEqual(lib.presets[0].settings)
  })
})

describe('isModified', () => {
  it('isModified false right after selecting a collection', () => {
    const lib = library()
    selectCollection(lib, 'linked')
    expect(lib.working.collectionId).toBe('linked')
    expect(lib.working.settings).toEqual(lib.presets[1].settings)
    expect(isModified(lib)).toBe(false)
    selectCollection(lib, 'own')
    expect(isModified(lib)).toBe(false)
  })

  it('isModified true after url edit', () => {
    const lib = library()
    selectCollection(lib, 'linked')
    lib.working.urls += '\nhttps://new.test/'
    expect(isModified(lib)).toBe(true)
  })

  it('isModified ignores url whitespace differences', () => {
    const lib = library()
    selectCollection(lib, 'linked')
    lib.working.urls = '  https://a.test/ \n\n\t https://b.test/  \n'
    expect(isModified(lib)).toBe(false)
  })

  it('isModified true after a settings edit', () => {
    const lib = library()
    selectCollection(lib, 'own')
    lib.working.settings.mobile = false
    expect(isModified(lib)).toBe(true)
  })

  it('isModified ignores the order of sizes and themes', () => {
    const lib = library()
    selectCollection(lib, 'own')
    lib.working.settings.sizes.reverse()
    lib.working.settings.themes.reverse()
    expect(isModified(lib)).toBe(false)
  })

  it('without a collection compares with the selected preset only', () => {
    const lib = library()
    lib.working.urls = 'https://anything.test/'
    expect(isModified(lib)).toBe(false)
    lib.working.settings.dpr = 3
    expect(isModified(lib)).toBe(true)
    selectPreset(lib, 'p2')
    expect(isModified(lib)).toBe(false)
  })
})

describe('selection', () => {
  it('selecting no collection keeps the working urls and settings', () => {
    const lib = library()
    selectCollection(lib, 'own')
    selectCollection(lib, null)
    expect(lib.working.collectionId).toBeNull()
    expect(lib.working.urls).toBe('https://c.test/')
    expect(lib.working.settings.wait).toBe(500)
  })

  it('selectPreset replaces the working settings with a copy', () => {
    const lib = library()
    selectPreset(lib, 'p2')
    expect(lib.working.presetId).toBe('p2')
    expect(lib.working.settings).toEqual(lib.presets[1].settings)
    lib.working.settings.hide.push('#more')
    expect(lib.presets[1].settings.hide).toEqual(['#chat'])
  })

  it('a selected collection is a copy, not the stored one', () => {
    const lib = library()
    selectCollection(lib, 'own')
    lib.working.settings.sizes.push('1920x1080')
    expect(lib.collections[1].settings!.sizes).toEqual(['1520x949', '390x774'])
  })
})

describe('saveCollection', () => {
  it('saveCollection with settings stores own copy', () => {
    const lib = library()
    lib.working.urls = 'https://x.test/\n https://y.test/ '
    lib.working.settings.wait = 250
    const id = saveCollection(lib, { name: 'New', withSettings: true, asNew: true })
    const c = lib.collections.find((c) => c.id === id)!
    expect(c.name).toBe('New')
    expect(c.urls).toEqual(['https://x.test/', 'https://y.test/'])
    expect(c.settings).toEqual(lib.working.settings)
    expect(c.settings).not.toBe(lib.working.settings)
    expect(c.presetId).toBeNull()
    expect(lib.working.collectionId).toBe(id)
    expect(isModified(lib)).toBe(false)
  })

  it('saveCollection without settings links preset and keeps urls only', () => {
    const lib = library()
    selectPreset(lib, 'p2')
    lib.working.urls = 'https://x.test/'
    lib.working.settings.wait = 250
    const id = saveCollection(lib, {
      name: 'Linked new',
      withSettings: false,
      presetId: 'p2',
      asNew: true,
    })
    const c = lib.collections.find((c) => c.id === id)!
    expect(c.urls).toEqual(['https://x.test/'])
    expect(c.settings).toBeNull()
    expect(c.presetId).toBe('p2')
    // The setting change stays unsaved.
    expect(isModified(lib)).toBe(true)
  })

  it('saveCollection without settings links the given preset, not a fallback', () => {
    const lib = library()
    lib.working.presetId = null
    const id = saveCollection(lib, {
      name: 'Linked',
      withSettings: false,
      presetId: 'p2',
      asNew: true,
    })
    expect(lib.collections.find((c) => c.id === id)!.presetId).toBe('p2')
  })

  it('saveCollection without settings refuses an unknown preset', () => {
    const lib = library()
    const before = JSON.stringify(lib)
    expect(() =>
      saveCollection(lib, { name: 'X', withSettings: false, presetId: 'missing', asNew: true }),
    ).toThrow(/missing/)
    expect(JSON.stringify(lib)).toBe(before)
  })

  it('saving the selected collection updates it in place', () => {
    const lib = library()
    selectCollection(lib, 'own')
    lib.working.urls += '\nhttps://d.test/'
    const id = saveCollection(lib, { name: 'Own 2', withSettings: true, asNew: false })
    expect(id).toBe('own')
    expect(lib.collections).toHaveLength(2)
    expect(lib.collections[1].name).toBe('Own 2')
    expect(lib.collections[1].urls).toEqual(['https://c.test/', 'https://d.test/'])
    expect(isModified(lib)).toBe(false)
  })

  it('without a selected collection a save creates one', () => {
    const lib = library()
    saveCollection(lib, { name: 'Fresh', withSettings: true, asNew: false })
    expect(lib.collections).toHaveLength(3)
  })
})

describe('presets', () => {
  it('savePreset as new stores and selects a copy of the working settings', () => {
    const lib = library()
    lib.working.settings.dpr = 2
    const id = savePreset(lib, { name: 'Retina', asNew: true })
    const p = lib.presets.find((p) => p.id === id)!
    expect(p.name).toBe('Retina')
    expect(p.settings).toEqual(lib.working.settings)
    expect(p.settings).not.toBe(lib.working.settings)
    expect(lib.working.presetId).toBe(id)
    expect(lib.presets).toHaveLength(3)
  })

  it('savePreset updates the selected preset in place', () => {
    const lib = library()
    lib.working.settings.dpr = 2
    expect(savePreset(lib, { name: 'Standard', asNew: false })).toBe('standard')
    expect(lib.presets).toHaveLength(2)
    expect(lib.presets[0].settings.dpr).toBe(2)
  })

  it('delete_linked_preset_keeps_collections_clean', () => {
    const lib = library()
    selectCollection(lib, 'linked')
    expect(deletePreset(lib, 'p2')).toBe(true)
    expect(lib.presets.map((p) => p.id)).toEqual(['standard'])
    expect(lib.collections[0].settings).toEqual(settings({ dpr: 2, hide: ['#chat'] }))
    expect(lib.collections[0].presetId).toBeNull()
    expect(lib.working.presetId).toBeNull()
    expect(isModified(lib)).toBe(false)
  })

  it('the last preset is never deleted', () => {
    const lib = library()
    expect(deletePreset(lib, 'p2')).toBe(true)
    expect(deletePreset(lib, 'standard')).toBe(false)
    expect(lib.presets).toHaveLength(1)
  })
})

describe('collections', () => {
  it('renames, duplicates and deletes', () => {
    const lib = library()
    renameCollection(lib, 'own', 'Mine')
    expect(lib.collections[1].name).toBe('Mine')

    const copy = duplicateCollection(lib, 'own', 'Mine copy')!
    const c = lib.collections.find((c) => c.id === copy)!
    expect(copy).not.toBe('own')
    expect(c.name).toBe('Mine copy')
    expect(c.urls).toEqual(lib.collections[1].urls)
    expect(c.settings).toEqual(lib.collections[1].settings)
    expect(c.settings).not.toBe(lib.collections[1].settings)

    selectCollection(lib, 'own')
    deleteCollection(lib, 'own')
    expect(lib.collections.map((c) => c.id)).toEqual(['linked', copy])
    expect(lib.working.collectionId).toBeNull()
    expect(lib.working.urls).toBe('https://c.test/')
  })
})

describe('size chips', () => {
  it('addSizeChip accepts 1280×800 and rejects 12x', () => {
    const lib = library()
    expect(addSizeChip(lib, ' 1280 × 800 ')).toBe(true)
    expect(lib.sizeChips).toContain('1280x800')
    expect(lib.working.settings.sizes).toContain('1280x800')

    for (const raw of ['12x', 'wide', '0x900', '900x0', '-1x5', '1.5x2', '']) {
      expect(addSizeChip(lib, raw), raw).toBe(false)
    }
    expect(lib.sizeChips).toEqual(['1520x949', '390x774', '1920x1080', '1280x800'])
  })

  it('addSizeChip accepts every separator and never duplicates', () => {
    const lib = library()
    expect(addSizeChip(lib, '1280X800')).toBe(true)
    expect(addSizeChip(lib, '1280*800')).toBe(true)
    expect(addSizeChip(lib, '1520x949')).toBe(true)
    expect(lib.sizeChips).toEqual(['1520x949', '390x774', '1920x1080', '1280x800'])
    expect(lib.working.settings.sizes).toEqual(['1520x949', '390x774', '1280x800'])
  })

  it('removeSizeChip drops the chip and its working selection', () => {
    const lib = library()
    removeSizeChip(lib, '390x774')
    expect(lib.sizeChips).toEqual(['1520x949', '1920x1080'])
    expect(lib.working.settings.sizes).toEqual(['1520x949'])
  })

  it('shownSizes adds selected sizes that are missing from the chip list', () => {
    const lib = library()
    expect(shownSizes(lib)).toEqual(['1520x949', '390x774', '1920x1080'])
    lib.working.settings.sizes = ['1366x768', '390x774', '800x600']
    expect(shownSizes(lib)).toEqual(['1520x949', '390x774', '1920x1080', '1366x768', '800x600'])
  })
})

describe('settings text fields', () => {
  it('parseCookieList follows the core rules', () => {
    expect(parseCookieList('')).toEqual({ ok: true, cookies: [] })
    expect(parseCookieList(' intro = 1 ;consent=0\nempty=; ;')).toEqual({
      ok: true,
      cookies: [
        { name: 'intro', value: '1' },
        { name: 'consent', value: '0' },
        { name: 'empty', value: '' },
      ],
    })
    expect(parseCookieList('a=b=c')).toEqual({ ok: true, cookies: [{ name: 'a', value: 'b=c' }] })
    expect(parseCookieList('intro=1; novalue')).toEqual({ ok: false, invalid: 'novalue' })
    expect(parseCookieList(' =1')).toEqual({ ok: false, invalid: '=1' })
  })

  it('formatCookies is read back by parseCookieList', () => {
    const cookies = [
      { name: 'intro', value: '1' },
      { name: 'consent', value: '' },
    ]
    expect(formatCookies(cookies)).toBe('intro=1; consent=')
    expect(parseCookieList(formatCookies(cookies))).toEqual({ ok: true, cookies })
  })

  it('splitHide splits on commas and newlines', () => {
    expect(splitHide('')).toEqual([])
    expect(splitHide('#chat, .promo-bar\n\n  [data-x] ,')).toEqual([
      '#chat',
      '.promo-bar',
      '[data-x]',
    ])
  })

  it('isFullPath follows the rules of the system the app runs on, as the backend does', () => {
    // The backend's test (commands.rs) checks the same paths on its system.
    for (const style of ['unix', 'windows'] as const) {
      for (const path of fullPaths[style].accepted) {
        expect(isFullPath(path, style), `${style}: ${path}`).toBe(true)
      }
      for (const path of fullPaths[style].rejected) {
        expect(isFullPath(path, style), `${style}: ${path}`).toBe(false)
      }
    }
  })

  it('isFullPath accepts what either system accepts until the system is known', () => {
    for (const path of [...fullPaths.unix.accepted, ...fullPaths.windows.accepted]) {
      expect(isFullPath(path, null), path).toBe(true)
    }
    for (const path of ['', '  ', 'shots', './shots', '..\\shots', '~other/x', ' /x', 'C:shots']) {
      expect(isFullPath(path, null), path).toBe(false)
    }
  })
})

describe('useLibrary', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.mocked(api.saveLibrary).mockReset().mockResolvedValue(true)
    vi.mocked(api.loadLibrary).mockReset()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  function loads(outcome: LoadOutcome) {
    vi.mocked(api.loadLibrary).mockResolvedValue({ library: library(), outcome })
  }

  async function changeAndWait(store: ReturnType<typeof createLibrary>) {
    store.lib.value!.working.urls = 'https://changed.test/'
    await nextTick()
    await vi.advanceTimersByTimeAsync(1000)
  }

  it('too_new_library_is_read_only', async () => {
    loads('too-new')
    // The backend keeps the edit for the session but writes nothing.
    vi.mocked(api.saveLibrary).mockResolvedValue(false)
    const store = createLibrary()
    await store.load()
    expect(store.readOnly.value).toBe(true)
    await changeAndWait(store)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.saveLibrary).mock.calls[0][0].working.urls).toBe('https://changed.test/')
    expect(store.saveError.value).toBeNull()
  })

  it('recovery_failed_library_is_read_only', async () => {
    loads('recovery-failed')
    // The backend keeps the edit for the session but writes nothing.
    vi.mocked(api.saveLibrary).mockResolvedValue(false)
    const store = createLibrary()
    await store.load()
    expect(store.readOnly.value).toBe(true)
    await changeAndWait(store)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.saveLibrary).mock.calls[0][0].working.urls).toBe('https://changed.test/')
    expect(store.saveError.value).toBeNull()
  })

  it('saves changes debounced by 400 ms', async () => {
    loads('loaded')
    const store = createLibrary()
    await store.load()
    expect(store.readOnly.value).toBe(false)
    await vi.advanceTimersByTimeAsync(1000)
    expect(api.saveLibrary).not.toHaveBeenCalled()

    store.lib.value!.working.urls = 'https://one.test/'
    await nextTick()
    await vi.advanceTimersByTimeAsync(300)
    store.lib.value!.working.urls = 'https://two.test/'
    await nextTick()
    await vi.advanceTimersByTimeAsync(399)
    expect(api.saveLibrary).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.saveLibrary).mock.calls[0][0].working.urls).toBe('https://two.test/')
  })

  it('reports a failed save', async () => {
    loads('loaded')
    vi.mocked(api.saveLibrary).mockRejectedValue('cannot save the library: disk full')
    const store = createLibrary()
    await store.load()
    await changeAndWait(store)
    expect(store.saveError.value).toBe('cannot save the library: disk full')
  })

  it('saves never overlap: a new one starts once the one in flight has settled', async () => {
    loads('loaded')
    const settle: (() => void)[] = []
    vi.mocked(api.saveLibrary).mockImplementation(
      () => new Promise<boolean>((r) => settle.push(() => r(true))),
    )
    const store = createLibrary()
    await store.load()
    await changeAndWait(store)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)

    // A change flushed at once (closing the window) while the first save runs.
    store.lib.value!.working.urls = 'https://later.test/'
    await nextTick()
    let flushed = false
    const flushing = store.flush().then(() => (flushed = true))
    await vi.advanceTimersByTimeAsync(0)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)

    settle[0]()
    await vi.advanceTimersByTimeAsync(0)
    expect(api.saveLibrary).toHaveBeenCalledTimes(2)
    expect(vi.mocked(api.saveLibrary).mock.calls[1][0].working.urls).toBe('https://later.test/')
    expect(flushed).toBe(false)
    settle[1]()
    await flushing
    expect(flushed).toBe(true)
  })

  it('flush waits for a save already on its way', async () => {
    loads('loaded')
    let saved!: () => void
    vi.mocked(api.saveLibrary).mockImplementation(
      () => new Promise<boolean>((r) => (saved = () => r(true))),
    )
    const store = createLibrary()
    await store.load()
    await changeAndWait(store)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)

    let flushed = false
    const flushing = store.flush().then(() => (flushed = true))
    await vi.advanceTimersByTimeAsync(0)
    expect(flushed).toBe(false)
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)
    saved()
    await flushing
    expect(flushed).toBe(true)
  })
})
