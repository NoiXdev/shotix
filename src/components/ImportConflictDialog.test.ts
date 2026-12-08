import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import type { ImportResult } from '../lib/types'
import { mountI18n, testSettings } from '../test/fixtures'
import ImportConflictDialog from './ImportConflictDialog.vue'

enableAutoUnmount(afterEach)

const { out: _out, ...exchanged } = testSettings()
void _out

const collectionFile = {
  schema: 1,
  kind: 'collection' as const,
  name: 'Relaunch',
  urls: ['https://example.com/'],
  settings: exchanged,
  presetName: 'Standard',
}

async function show(result: ImportResult) {
  const wrapper = mountI18n(ImportConflictDialog, { props: { result } })
  await nextTick()
  return wrapper
}

function buttons(): string[] {
  return [...document.body.querySelectorAll('[data-testid^="import-"]')].map((b) =>
    b.textContent!.trim(),
  )
}

function click(label: string) {
  const b = [...document.body.querySelectorAll('button')].find(
    (b) => b.textContent?.trim() === label,
  )
  b!.click()
}

describe('ImportConflictDialog', () => {
  it('ImportConflictDialog emits choice', async () => {
    const w = await show({
      file: collectionFile,
      conflict: { kind: 'preset-name-exists', presetId: 'p1' },
    })
    expect(document.body.textContent).toContain('A preset called “Standard” already exists.')
    expect(buttons()).toEqual(['Link to the existing preset', 'Keep its own settings'])
    click('Keep its own settings')
    await nextTick()
    expect(w.emitted('choose')).toEqual([['keep-own-settings', false]])
  })

  it('a collection name clash offers replace or keep both', async () => {
    const w = await show({
      file: collectionFile,
      conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: null },
    })
    expect(document.body.textContent).toContain('A collection called “Relaunch” already exists.')
    expect(buttons()).toEqual(['Replace', 'Keep both'])
    click('Replace')
    await nextTick()
    expect(w.emitted('choose')).toEqual([['replace', false]])
  })

  it('a collection and a preset name clash are asked about in two steps', async () => {
    const w = await show({
      file: collectionFile,
      conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: 'p1' },
    })
    expect(document.body.textContent).toContain('A collection called “Relaunch” already exists.')
    expect(buttons()).toEqual(['Replace', 'Keep both'])
    click('Keep both')
    await nextTick()
    expect(w.emitted('choose')).toBeUndefined()
    expect(document.body.textContent).toContain('A preset called “Standard” already exists.')
    expect(buttons()).toEqual(['Link to the existing preset', 'Keep its own settings'])
    click('Link to the existing preset')
    await nextTick()
    expect(w.emitted('choose')).toEqual([['keep-both', true]])

    // The next import starts with the first question again.
    await w.setProps({
      result: {
        file: collectionFile,
        conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: 'p1' },
      },
    })
    expect(buttons()).toEqual(['Replace', 'Keep both'])
    click('Replace')
    await nextTick()
    click('Keep its own settings')
    await nextTick()
    expect(w.emitted('choose')).toEqual([
      ['keep-both', true],
      ['replace', false],
    ])
  })

  it('closing the dialog at the second step cancels the import', async () => {
    const w = await show({
      file: collectionFile,
      conflict: { kind: 'collection-name-exists', collectionId: 'c1', presetId: 'p1' },
    })
    click('Replace')
    await nextTick()
    document.body.querySelector<HTMLButtonElement>('[data-testid="dialog-close"]')!.click()
    await nextTick()
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(w.emitted('choose')).toBeUndefined()
  })

  it('a preset name clash offers replace or keep both', async () => {
    const w = await show({
      file: { schema: 1, kind: 'preset', name: 'Team sites', settings: exchanged },
      conflict: { kind: 'preset-file-name-exists', presetId: 'p2' },
    })
    expect(document.body.textContent).toContain('A preset called “Team sites” already exists.')
    expect(buttons()).toEqual(['Replace', 'Keep both'])
    click('Keep both')
    await nextTick()
    expect(w.emitted('choose')).toEqual([['keep-both', false]])
  })

  it('closing the dialog cancels the import', async () => {
    const w = await show({
      file: collectionFile,
      conflict: { kind: 'preset-name-exists', presetId: 'p1' },
    })
    document.body.querySelector<HTMLButtonElement>('[data-testid="dialog-close"]')!.click()
    await nextTick()
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(w.emitted('choose')).toBeUndefined()
  })
})
