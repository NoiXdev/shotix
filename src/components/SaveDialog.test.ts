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

  it('a name in use shows an error and cannot be saved', async () => {
    const isTaken = (name: string, checked: boolean) =>
      name === 'Shop' || (checked && name === 'Standard')
    const w = await open({ kind: 'preset', name: 'Standard', presetSelected: true, isTaken })
    expect(document.body.querySelector('[role="alert"]')).toBeNull()
    expect(button('Save').disabled).toBe(false)

    // Ticking "as new" makes the current name a clash.
    checkbox()!.click()
    await nextTick()
    expect(document.body.querySelector('[role="alert"]')!.textContent!.trim()).toBe(
      'This name is already taken.',
    )
    expect(nameInput().getAttribute('aria-invalid')).toBe('true')
    expect(button('Save').disabled).toBe(true)

    nameInput().value = ' Shop '
    nameInput().dispatchEvent(new Event('input'))
    checkbox()!.click()
    await nextTick()
    expect(button('Save').disabled).toBe(true)
    nameInput().closest('form')!.dispatchEvent(new Event('submit'))
    await nextTick()
    expect(w.emitted('save')).toBeUndefined()
  })

  it('warns that changed settings stay unsaved while unticked', async () => {
    const hint = 'Your setting changes are not saved — tick the box or save a preset.'
    const w = await open({
      kind: 'collection',
      name: 'Relaunch',
      ownSettings: false,
      presetSelected: true,
      settingsDiffer: true,
    })
    expect(document.body.querySelector('[data-testid="unsaved-settings"]')!.textContent).toBe(hint)
    checkbox()!.click()
    await nextTick()
    expect(document.body.textContent).not.toContain(hint)
    w.unmount()

    // Settings as the preset has them: nothing to warn about.
    await open({ kind: 'collection', name: 'Relaunch', ownSettings: false, presetSelected: true })
    expect(document.body.textContent).not.toContain(hint)
  })

  it('explains a forced "save settings with it"', async () => {
    let w = await open({
      kind: 'collection',
      name: 'Shop',
      ownSettings: false,
      presetSelected: false,
    })
    expect(document.body.textContent).toContain(
      'No preset is selected, so the settings are saved with the collection.',
    )
    w.unmount()
    w = await open({ kind: 'collection', name: 'Shop', ownSettings: false, presetSelected: true })
    expect(document.body.textContent).not.toContain('No preset is selected')
    w.unmount()
  })
})
