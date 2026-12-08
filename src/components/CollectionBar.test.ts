import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { Select } from '@noix-dev/brix-vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import * as api from '../lib/api'
import type { Library } from '../lib/types'
import { useLibrary } from '../lib/useLibrary'
import { mountI18n, testLibrary, testSettings, useTestLibrary } from '../test/fixtures'
import CollectionBar from './CollectionBar.vue'

vi.mock('../lib/api')

enableAutoUnmount(afterEach)

beforeEach(() => vi.resetAllMocks())

function bodyButton(label: string): HTMLButtonElement {
  const found = [...document.body.querySelectorAll('button')].find(
    (b) => b.textContent?.trim() === label,
  )
  if (!found) throw new Error(`no button "${label}"`)
  return found
}

/** Opens the `⋯` menu and picks `label`. */
async function menu(wrapper: ReturnType<typeof mountI18n>, label: string) {
  await wrapper.get('[aria-label="Manage collection"]').trigger('keydown', { key: 'Enter' })
  await flushPromises()
  const item = [...document.body.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (i) => i.textContent?.trim() === label,
  )
  if (!item) throw new Error(`no menu item "${label}"`)
  item.click()
  await flushPromises()
}

describe('CollectionBar', () => {
  it('CollectionBar shows modified and enables save', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(CollectionBar)
    const save = () => wrapper.get('[data-testid="collection-save"]')
    expect(wrapper.text()).not.toContain('Modified')
    expect(save().attributes('disabled')).toBeDefined()

    lib.working.urls += '\nhttps://example.com/contact/'
    await nextTick()
    expect(wrapper.text()).toContain('Modified')
    expect(save().attributes('disabled')).toBeUndefined()

    // Saving the linked collection: the dialog keeps it linked by default.
    await save().trigger('click')
    await nextTick()
    expect(document.body.querySelector<HTMLInputElement>('#save-name')!.value).toBe('Relaunch')
    expect(document.body.querySelector('[role="checkbox"]')!.getAttribute('aria-checked')).toBe(
      'false',
    )
    bodyButton('Save').click()
    await nextTick()
    expect(lib.collections[0]).toMatchObject({
      id: 'c1',
      urls: ['https://example.com/', 'https://example.com/about/', 'https://example.com/contact/'],
      settings: null,
      presetId: 'p1',
    })
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('a save without settings links the selected preset', async () => {
    const lib = useTestLibrary()
    lib.working.presetId = 'p2'
    lib.working.settings = testSettings({ dpr: 2, sizes: ['1920x1080'] })
    const wrapper = mountI18n(CollectionBar)
    await wrapper.get('[data-testid="collection-save"]').trigger('click')
    await nextTick()
    bodyButton('Save').click()
    await nextTick()
    expect(lib.collections[0]).toMatchObject({ settings: null, presetId: 'p2' })
  })

  it('new collection saves the typed URLs under the given name', async () => {
    const lib = useTestLibrary()
    // Typed with no collection selected: nothing else holds these URLs.
    lib.working.collectionId = null
    lib.working.urls = 'https://typed.test/\nhttps://typed.test/about/'
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'New collection…')
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    expect(name.value).toBe('')
    name.value = 'Fresh'
    name.dispatchEvent(new Event('input'))
    await nextTick()
    bodyButton('Save').click()
    await nextTick()
    const fresh = lib.collections.find((c) => c.name === 'Fresh')!
    expect(fresh).toMatchObject({
      urls: ['https://typed.test/', 'https://typed.test/about/'],
      settings: testSettings(),
      presetId: null,
    })
    expect(lib.working.collectionId).toBe(fresh.id)
    expect(lib.working.urls).toBe('https://typed.test/\nhttps://typed.test/about/')
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('new collection with an empty field saves an empty list', async () => {
    const lib = useTestLibrary()
    lib.working.collectionId = null
    lib.working.urls = ''
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'New collection…')
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    name.value = 'Empty'
    name.dispatchEvent(new Event('input'))
    await nextTick()
    bodyButton('Save').click()
    await nextTick()
    expect(lib.collections.find((c) => c.name === 'Empty')).toMatchObject({ urls: [] })
  })

  it('the save dialog warns when changed settings would stay unsaved', async () => {
    const lib = useTestLibrary()
    lib.working.settings.dpr = 2
    const wrapper = mountI18n(CollectionBar)
    await wrapper.get('[data-testid="collection-save"]').trigger('click')
    await nextTick()
    // The linked collection is saved unticked by default.
    expect(document.body.querySelector('[data-testid="unsaved-settings"]')).not.toBeNull()
    bodyButton('Cancel').click()
    await nextTick()

    lib.working.settings.dpr = 1
    lib.working.urls += '\nhttps://example.com/contact/'
    await nextTick()
    await wrapper.get('[data-testid="collection-save"]').trigger('click')
    await nextTick()
    expect(document.body.querySelector('[data-testid="unsaved-settings"]')).toBeNull()
  })

  it('rename, duplicate and delete', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(CollectionBar)

    await menu(wrapper, 'Rename…')
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    name.value = 'Relaunch 2026'
    name.dispatchEvent(new Event('input'))
    await nextTick()
    bodyButton('Save').click()
    await nextTick()
    expect(lib.collections[0].name).toBe('Relaunch 2026')
    expect(wrapper.get('[aria-label="Collection"]').text()).toBe('Relaunch 2026')

    await menu(wrapper, 'Duplicate')
    expect(lib.collections.map((c) => c.name)).toEqual([
      'Relaunch 2026',
      'Shop',
      'Relaunch 2026 (copy)',
    ])
    expect(lib.working.collectionId).toBe(lib.collections[2].id)

    await menu(wrapper, 'Delete')
    expect(document.body.textContent).toContain(
      'Delete “Relaunch 2026 (copy)”? This cannot be undone.',
    )
    document.body
      .querySelector<HTMLButtonElement>('[data-testid="confirm-dialog-confirm"]')!
      .click()
    await nextTick()
    expect(lib.collections.map((c) => c.name)).toEqual(['Relaunch 2026', 'Shop'])
    expect(lib.working.collectionId).toBeNull()
  })

  it('export hands the library, the kind and the id to the backend', async () => {
    vi.mocked(api.exportExchange).mockResolvedValue(true)
    const lib = useTestLibrary()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Export…')
    expect(api.exportExchange).toHaveBeenCalledWith(lib, 'collection', 'c1')

    vi.mocked(api.exportExchange).mockRejectedValue('cannot save the file: denied')
    await menu(wrapper, 'Export…')
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The export failed: cannot save the file: denied',
    )
  })

  it('import without conflict applies and selects the collection', async () => {
    const lib = useTestLibrary()
    const { out: _out, ...exchanged } = testSettings({ dpr: 3 })
    void _out
    const file = {
      schema: 1,
      kind: 'collection' as const,
      name: 'Imported',
      urls: ['https://imported.test/'],
      settings: exchanged,
      presetName: null,
    }
    vi.mocked(api.importExchange).mockResolvedValue({ file, conflict: { kind: 'none' } })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => {
      const next = JSON.parse(JSON.stringify(l)) as Library
      next.collections.push({
        id: 'new',
        name: 'Imported',
        urls: file.urls,
        settings: testSettings({ dpr: 3 }),
        presetId: null,
      })
      return next
    })
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    expect(api.applyImport).toHaveBeenCalledWith(lib, file, 'keep-both', false)
    const state = useLibrary().lib.value!
    expect(state.collections.map((c) => c.id)).toEqual(['c1', 'c2', 'new'])
    expect(state.working.collectionId).toBe('new')
    expect(state.working.settings.dpr).toBe(3)
  })

  it('import with a conflict asks first', async () => {
    useTestLibrary()
    const { out: _out, ...exchanged } = testSettings()
    void _out
    const file = { schema: 1, kind: 'preset' as const, name: 'Standard', settings: exchanged }
    vi.mocked(api.importExchange).mockResolvedValue({
      file,
      conflict: { kind: 'preset-file-name-exists', presetId: 'p1' },
    })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => l)
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    expect(api.applyImport).not.toHaveBeenCalled()
    bodyButton('Keep both').click()
    await flushPromises()
    expect(vi.mocked(api.applyImport).mock.calls[0][2]).toBe('keep-both')
  })

  it('shows a failed import', async () => {
    useTestLibrary()
    vi.mocked(api.importExchange).mockRejectedValue('not a valid shotix file: eof')
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The import failed: not a valid shotix file: eof',
    )
  })

  it('without a selection the collection actions are off', async () => {
    const lib = testLibrary()
    lib.working.collectionId = null
    useTestLibrary(lib)
    const wrapper = mountI18n(CollectionBar)
    await wrapper.get('[aria-label="Manage collection"]').trigger('keydown', { key: 'Enter' })
    await flushPromises()
    const disabled = [...document.body.querySelectorAll('[role="menuitem"][data-disabled]')].map(
      (i) => i.textContent?.trim(),
    )
    expect(disabled).toEqual(['Rename…', 'Duplicate', 'Export…', 'Delete'])
  })

  it('switching away from unsaved changes asks first', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(CollectionBar)
    const pick = async (id: string) => {
      wrapper.findComponent(Select).vm.$emit('update:modelValue', id)
      await nextTick()
    }

    // Unmodified: switches at once.
    await pick('c2')
    expect(lib.working.collectionId).toBe('c2')
    expect(document.body.textContent).not.toContain('Discard unsaved changes?')

    lib.working.urls = 'https://edited.test/'
    await nextTick()
    await pick('c1')
    expect(document.body.textContent).toContain('Discard unsaved changes?')
    expect(lib.working.collectionId).toBe('c2')

    // Cancel keeps everything.
    document.body.querySelector<HTMLButtonElement>('[data-testid="confirm-dialog-cancel"]')!.click()
    await nextTick()
    expect(lib.working).toMatchObject({ collectionId: 'c2', urls: 'https://edited.test/' })

    await pick('c1')
    bodyButton('Discard').click()
    await nextTick()
    expect(lib.working.collectionId).toBe('c1')
    expect(lib.working.urls).toBe('https://example.com/\nhttps://example.com/about/')

    // "No collection" only unlinks, so it never asks.
    lib.working.urls = 'https://edited.test/'
    await nextTick()
    await pick('none')
    expect(lib.working).toMatchObject({ collectionId: null, urls: 'https://edited.test/' })
  })

  it('an import does not drop unsaved changes without asking', async () => {
    const lib = useTestLibrary()
    lib.working.urls = 'https://edited.test/'
    const { out: _out, ...exchanged } = testSettings()
    void _out
    const file = {
      schema: 1,
      kind: 'collection' as const,
      name: 'Imported',
      urls: ['https://imported.test/'],
      settings: exchanged,
      presetName: null,
    }
    vi.mocked(api.importExchange).mockResolvedValue({ file, conflict: { kind: 'none' } })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => {
      const next = JSON.parse(JSON.stringify(l)) as Library
      next.collections.push({
        id: 'new',
        name: 'Imported',
        urls: file.urls,
        settings: testSettings(),
        presetId: null,
      })
      return next
    })
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    const state = useLibrary().lib.value!
    expect(state.collections.map((c) => c.id)).toEqual(['c1', 'c2', 'new'])
    expect(document.body.textContent).toContain('Discard unsaved changes?')
    document.body.querySelector<HTMLButtonElement>('[data-testid="confirm-dialog-cancel"]')!.click()
    await nextTick()
    expect(state.working).toMatchObject({ collectionId: 'c1', urls: 'https://edited.test/' })
    expect(wrapper.get('[data-testid="collection-notice"]').text()).toBe(
      'The collection “Imported” was imported but not opened.',
    )
  })

  it('collection names stay unique', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(CollectionBar)
    const typeName = async (name: string) => {
      const input = document.body.querySelector<HTMLInputElement>('#save-name')!
      input.value = name
      input.dispatchEvent(new Event('input'))
      await nextTick()
    }

    await menu(wrapper, 'Rename…')
    await typeName('Shop')
    expect(document.body.textContent).toContain('This name is already taken.')
    expect(bodyButton('Save').disabled).toBe(true)
    // Its own name is no clash.
    await typeName('Relaunch')
    expect(bodyButton('Save').disabled).toBe(false)
    bodyButton('Cancel').click()
    await nextTick()

    await menu(wrapper, 'New collection…')
    await typeName('Relaunch')
    expect(bodyButton('Save').disabled).toBe(true)
    bodyButton('Cancel').click()
    await nextTick()

    // Duplicates count up.
    await menu(wrapper, 'Duplicate')
    lib.working.collectionId = 'c1'
    await menu(wrapper, 'Duplicate')
    lib.working.collectionId = 'c1'
    await menu(wrapper, 'Duplicate')
    expect(lib.collections.map((c) => c.name)).toEqual([
      'Relaunch',
      'Shop',
      'Relaunch (copy)',
      'Relaunch (copy 2)',
      'Relaunch (copy 3)',
    ])
  })

  /** An import of "Relaunch" that replaces the selected collection `c1`. */
  function importReplacingSelected() {
    const { out: _out, ...exchanged } = testSettings({ dpr: 3 })
    void _out
    const file = {
      schema: 1,
      kind: 'collection' as const,
      name: 'Relaunch',
      urls: ['https://replaced.test/'],
      settings: exchanged,
      presetName: null,
    }
    vi.mocked(api.importExchange).mockResolvedValue({
      file,
      conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: null },
    })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => {
      const next = JSON.parse(JSON.stringify(l)) as Library
      Object.assign(next.collections[0], {
        urls: file.urls,
        settings: testSettings({ dpr: 3 }),
        presetId: null,
      })
      return next
    })
  }

  /** An import of the preset "Standard" that replaces `p1`, the selected preset. */
  function importReplacingSelectedPreset() {
    const { out: _out, ...exchanged } = testSettings({ dpr: 3 })
    void _out
    const file = { schema: 1, kind: 'preset' as const, name: 'Standard', settings: exchanged }
    vi.mocked(api.importExchange).mockResolvedValue({
      file,
      conflict: { kind: 'preset-file-name-exists', presetId: 'p1' },
    })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => {
      const next = JSON.parse(JSON.stringify(l)) as Library
      next.presets[0].settings = testSettings({ dpr: 3 })
      return next
    })
  }

  it('import replace of the selected preset reloads the working settings', async () => {
    useTestLibrary()
    importReplacingSelectedPreset()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    const state = useLibrary().lib.value!
    expect(state.working).toMatchObject({ collectionId: 'c1', presetId: 'p1' })
    expect(state.working.settings.dpr).toBe(3)
    expect(document.body.textContent).not.toContain('Discard unsaved changes?')
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('import replace of the selected preset asks before dropping changed settings', async () => {
    const lib = useTestLibrary()
    lib.working.settings.dpr = 2
    importReplacingSelectedPreset()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    let state = useLibrary().lib.value!
    expect(document.body.textContent).toContain('Discard unsaved changes?')
    document.body.querySelector<HTMLButtonElement>('[data-testid="confirm-dialog-cancel"]')!.click()
    await nextTick()
    expect(state.working.settings.dpr).toBe(2)
    expect(wrapper.get('[data-testid="collection-notice"]').text()).toBe(
      'The preset “Standard” was imported but not loaded.',
    )

    // Again, and this time the changes go.
    state.working.settings.dpr = 2
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    bodyButton('Discard').click()
    await nextTick()
    state = useLibrary().lib.value!
    expect(state.working).toMatchObject({ collectionId: 'c1', presetId: 'p1' })
    expect(state.working.settings.dpr).toBe(3)
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('import replace of a preset that is not selected leaves the working state alone', async () => {
    const lib = useTestLibrary()
    lib.working.presetId = 'p2'
    lib.working.settings = testSettings({ dpr: 2, sizes: ['1920x1080'] })
    importReplacingSelectedPreset()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    const state = useLibrary().lib.value!
    expect(state.working.presetId).toBe('p2')
    expect(state.working.settings.dpr).toBe(2)
    expect(document.body.textContent).not.toContain('Discard unsaved changes?')
  })

  it('import replace can link the existing preset when its name clashes too', async () => {
    useTestLibrary()
    const { out: _out, ...exchanged } = testSettings({ dpr: 2, sizes: ['1920x1080'] })
    void _out
    const file = {
      schema: 1,
      kind: 'collection' as const,
      name: 'Relaunch',
      urls: ['https://replaced.test/'],
      settings: exchanged,
      presetName: 'Team sites',
    }
    vi.mocked(api.importExchange).mockResolvedValue({
      file,
      conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: 'p2' },
    })
    vi.mocked(api.applyImport).mockImplementation(async (l: Library) => {
      const next = JSON.parse(JSON.stringify(l)) as Library
      Object.assign(next.collections[0], { urls: file.urls, settings: null, presetId: 'p2' })
      return next
    })
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    expect(api.applyImport).not.toHaveBeenCalled()
    bodyButton('Link to the existing preset').click()
    await flushPromises()
    expect(vi.mocked(api.applyImport).mock.calls[0].slice(2)).toEqual(['replace', true])
    const state = useLibrary().lib.value!
    expect(state.working).toMatchObject({
      collectionId: 'c1',
      presetId: 'p2',
      urls: 'https://replaced.test/',
    })
    expect(state.working.settings.dpr).toBe(2)
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('import replace of the selected collection reloads its urls and settings', async () => {
    useTestLibrary()
    importReplacingSelected()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    const state = useLibrary().lib.value!
    expect(state.working).toMatchObject({
      collectionId: 'c1',
      urls: 'https://replaced.test/',
      presetId: null,
    })
    expect(state.working.settings.dpr).toBe(3)
    expect(document.body.textContent).not.toContain('Discard unsaved changes?')
    expect(wrapper.text()).not.toContain('Modified')
  })

  it('import replace of the modified selected collection reloads after the discard confirm', async () => {
    const lib = useTestLibrary()
    lib.working.urls = 'https://edited.test/'
    importReplacingSelected()
    const wrapper = mountI18n(CollectionBar)
    await menu(wrapper, 'Import…')
    bodyButton('Replace').click()
    await flushPromises()
    const state = useLibrary().lib.value!
    expect(document.body.textContent).toContain('Discard unsaved changes?')
    expect(state.working.urls).toBe('https://edited.test/')

    bodyButton('Discard').click()
    await nextTick()
    expect(state.working).toMatchObject({ collectionId: 'c1', urls: 'https://replaced.test/' })
    expect(state.working.settings.dpr).toBe(3)
    expect(wrapper.text()).not.toContain('Modified')
  })
})
