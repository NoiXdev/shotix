import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { mountI18n } from '../test/fixtures'
import SaveDialog from './SaveDialog.vue'

enableAutoUnmount(afterEach)

type Props = InstanceType<typeof SaveDialog>['$props']

async function open(props: Omit<Props, 'open'>) {
  const wrapper = mountI18n(SaveDialog, { props: { open: true, ...props } })
  await nextTick()
  return wrapper
}

function checkbox(): HTMLElement | null {
  return document.body.querySelector('[role="checkbox"]')
}

function nameInput(): HTMLInputElement {
  return document.body.querySelector<HTMLInputElement>('#save-name')!
}

function button(label: string): HTMLButtonElement {
  const found = [...document.body.querySelectorAll('button')].find(
    (b) => b.textContent?.trim() === label,
  )
  if (!found) throw new Error(`no button "${label}"`)
  return found
}

describe('SaveDialog', () => {
  it('SaveDialog checkbox default per case', async () => {
    // A new collection: ticked.
    let w = await open({ kind: 'collection', name: '', ownSettings: null, presetSelected: true })
    expect(document.body.textContent).toContain('Save collection')
    expect(document.body.textContent).toContain('Save settings with it')
    expect(checkbox()!.getAttribute('aria-checked')).toBe('true')
    w.unmount()

    // An existing collection linked to a preset: unticked.
    w = await open({
      kind: 'collection',
      name: 'Relaunch',
      ownSettings: false,
      presetSelected: true,
    })
    expect(checkbox()!.getAttribute('aria-checked')).toBe('false')
    expect(nameInput().value).toBe('Relaunch')
    w.unmount()

    // An existing collection with its own settings: ticked.
    w = await open({ kind: 'collection', name: 'Shop', ownSettings: true, presetSelected: true })
    expect(checkbox()!.getAttribute('aria-checked')).toBe('true')
    w.unmount()

    // No preset to link: settings must be saved with it.
    w = await open({ kind: 'collection', name: 'Shop', ownSettings: false, presetSelected: false })
    expect(checkbox()!.getAttribute('aria-checked')).toBe('true')
    expect(checkbox()!.hasAttribute('disabled')).toBe(true)
    w.unmount()
  })

  it('saves the name and the checkbox', async () => {
    const w = await open({
      kind: 'collection',
      name: 'Relaunch',
      ownSettings: false,
      presetSelected: true,
    })
    nameInput().value = '  Relaunch 2 '
    nameInput().dispatchEvent(new Event('input'))
    checkbox()!.click()
    await nextTick()
    button('Save').click()
    await nextTick()
    expect(w.emitted('save')).toEqual([[{ name: 'Relaunch 2', checked: true }]])
    expect(w.emitted('update:open')).toEqual([[false]])
  })

  it('an empty name cannot be saved', async () => {
    const w = await open({ kind: 'rename', name: '' })
    expect(button('Save').disabled).toBe(true)
    expect(checkbox()).toBeNull()
    expect(document.body.textContent).toContain('Rename collection')
    w.unmount()
  })

  it('preset: "as new" is off when a preset is selected and forced without one', async () => {
    const w = await open({ kind: 'preset', name: 'Standard', presetSelected: true })
    expect(document.body.textContent).toContain('Save preset')
    expect(document.body.textContent).toContain('Save as a new preset')
    expect(checkbox()!.getAttribute('aria-checked')).toBe('false')
    w.unmount()

    await open({ kind: 'preset', name: '', presetSelected: false })
    expect(checkbox()!.getAttribute('aria-checked')).toBe('true')
    expect(checkbox()!.hasAttribute('disabled')).toBe(true)
  })
})
