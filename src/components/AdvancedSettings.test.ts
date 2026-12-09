import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import * as api from '../lib/api'
import { pathStyle } from '../lib/platform'
import { mountI18n, useTestLibrary } from '../test/fixtures'
import AdvancedSettings from './AdvancedSettings.vue'

vi.mock('../lib/api')

enableAutoUnmount(afterEach)
afterEach(() => {
  pathStyle.value = null
})

beforeEach(() => {
  vi.resetAllMocks()
  localStorage.clear()
})

async function mountOpen() {
  localStorage.setItem('shotix.advanced-open', '1')
  const wrapper = mountI18n(AdvancedSettings)
  await nextTick()
  return wrapper
}

describe('AdvancedSettings', () => {
  it('subfolder switch edits the setting and hints at the folder name', async () => {
    const lib = useTestLibrary()
    lib.working.settings.subfolder = false
    const wrapper = await mountOpen()
    expect(wrapper.find('[data-testid="subfolder-hint"]').exists()).toBe(false)

    await wrapper.get('[data-testid="subfolder"]').trigger('click')
    expect(lib.working.settings.subfolder).toBe(true)
    // The loaded collection (Relaunch) leads the example.
    expect(wrapper.get('[data-testid="subfolder-hint"]').text()).toMatch(
      /^For example “Relaunch \d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}”$/,
    )

    lib.working.collectionId = null
    await nextTick()
    expect(wrapper.get('[data-testid="subfolder-hint"]').text()).toMatch(
      /^For example “\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}”$/,
    )
  })

  it('subfolder switch sits right under the output folder', async () => {
    useTestLibrary()
    const wrapper = await mountOpen()
    const html = wrapper.html()
    expect(html.indexOf('id="out"')).toBeLessThan(html.indexOf('data-testid="subfolder"'))
    expect(html.indexOf('data-testid="subfolder"')).toBeLessThan(
      html.indexOf('data-testid="update-check"'),
    )
  })

  it('always-on-top switch edits the library next to the update check', async () => {
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="always-on-top"]').trigger('click')
    expect(lib.alwaysOnTop).toBe(true)
    const html = wrapper.html()
    expect(html.indexOf('data-testid="update-check"')).toBeLessThan(
      html.indexOf('data-testid="always-on-top"'),
    )
  })

  it('AdvancedSettings collapsed by default', async () => {
    useTestLibrary()
    const wrapper = mountI18n(AdvancedSettings)
    const toggle = wrapper.get('[data-testid="advanced-toggle"]')
    expect(toggle.text()).toContain('Advanced settings')
    expect(toggle.attributes('aria-expanded')).toBe('false')
    expect(wrapper.find('#wait').exists()).toBe(false)

    await toggle.trigger('click')
    expect(toggle.attributes('aria-expanded')).toBe('true')
    expect(wrapper.find('#wait').exists()).toBe(true)
    expect(localStorage.getItem('shotix.advanced-open')).toBe('1')

    // The open state survives a restart.
    wrapper.unmount()
    const again = mountI18n(AdvancedSettings)
    expect(again.find('#wait').exists()).toBe(true)
    await again.get('[data-testid="advanced-toggle"]').trigger('click')
    expect(localStorage.getItem('shotix.advanced-open')).toBe('0')
  })

  it('cookies field shows error for novalue', async () => {
    const lib = useTestLibrary()
    lib.working.settings.cookies = [{ name: 'intro', value: '1' }]
    const wrapper = await mountOpen()
    const input = wrapper.get<HTMLInputElement>('#cookies')
    expect(input.element.value).toBe('intro=1')

    await input.setValue('intro=1; novalue')
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'Not a valid cookie: novalue (expected name=value)',
    )
    expect(input.attributes('aria-invalid')).toBe('true')
    // The last valid cookies stay.
    expect(lib.working.settings.cookies).toEqual([{ name: 'intro', value: '1' }])

    await input.setValue('intro=1; consent=0')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    expect(lib.working.settings.cookies).toEqual([
      { name: 'intro', value: '1' },
      { name: 'consent', value: '0' },
    ])
  })

  it('text fields write the settings', async () => {
    const lib = useTestLibrary()
    const wrapper = await mountOpen()

    await wrapper.get('#hide').setValue('#chat, .promo-bar')
    expect(lib.working.settings.hide).toEqual(['#chat', '.promo-bar'])

    await wrapper.get('#storage').setValue('theme')
    expect(lib.working.settings.storageThemeKey).toBe('theme')
    await wrapper.get('#storage').setValue('')
    expect(lib.working.settings.storageThemeKey).toBeNull()

    await wrapper.get('#wait').setValue('750')
    expect(lib.working.settings.wait).toBe(750)

    await wrapper.get('[data-testid="dpr-2"]').trigger('click')
    expect(lib.working.settings.dpr).toBe(2)

    await wrapper.get('#out').setValue('/elsewhere')
    expect(lib.working.settings.out).toBe('/elsewhere')
  })

  it('a preset switch refreshes the text fields', async () => {
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    lib.working.settings = {
      ...lib.working.settings,
      hide: ['#x'],
      cookies: [{ name: 'a', value: 'b' }],
    }
    await nextTick()
    expect(wrapper.get<HTMLInputElement>('#hide').element.value).toBe('#x')
    expect(wrapper.get<HTMLInputElement>('#cookies').element.value).toBe('a=b')
  })

  it('Choose … sets the output folder', async () => {
    vi.mocked(api.pickFolder).mockResolvedValue('/picked')
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="out-pick"]').trigger('click')
    await flushPromises()
    expect(lib.working.settings.out).toBe('/picked')

    vi.mocked(api.pickFolder).mockRejectedValue('no dialog')
    await wrapper.get('[data-testid="out-pick"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe('The selection failed: no dialog')
  })

  it('saves the working settings as a new preset', async () => {
    const lib = useTestLibrary()
    lib.working.settings.dpr = 3
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="preset-save"]').trigger('click')
    await nextTick()
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    expect(name.value).toBe('Standard')
    name.value = 'Retina'
    name.dispatchEvent(new Event('input'))
    document.body.querySelector<HTMLElement>('[role="checkbox"]')!.click()
    await nextTick()
    const save = [...document.body.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Save',
    )!
    save.click()
    await nextTick()
    expect(lib.presets.map((p) => p.name)).toEqual(['Standard', 'Team sites', 'Retina'])
    expect(lib.presets[2].settings.dpr).toBe(3)
    expect(lib.working.presetId).toBe(lib.presets[2].id)
  })

  it('saving the selected preset under a new name shows the new name', async () => {
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="preset-save"]').trigger('click')
    await nextTick()
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    name.value = 'Standard 2026'
    name.dispatchEvent(new Event('input'))
    await nextTick()
    const save = [...document.body.querySelectorAll('button')].find(
      (b) => b.textContent?.trim() === 'Save',
    )!
    save.click()
    await nextTick()
    expect(lib.presets[0].name).toBe('Standard 2026')
    expect(wrapper.get('[aria-label="Preset"]').text()).toBe('Standard 2026')
  })

  it('the update switch and the browser setting write the library', async () => {
    vi.mocked(api.detectBrowsers).mockResolvedValue([])
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="update-check"]').trigger('click')
    expect(lib.updateCheck).toBe(false)
    await wrapper.get('[data-testid="browser-custom"]').trigger('click')
    await flushPromises()
    expect(lib.browser).toEqual({ mode: 'custom', path: '' })
  })

  it('wait accepts whole milliseconds only', async () => {
    const lib = useTestLibrary()
    lib.working.settings.wait = 500
    const wrapper = await mountOpen()
    const wait = wrapper.get('#wait')
    for (const bad of ['', '-5', '1.5']) {
      await wait.setValue(bad)
      expect(wrapper.get('#wait-error').text(), bad).toBe(
        'Enter a whole number of milliseconds (0 or more).',
      )
      expect(wait.attributes('aria-invalid'), bad).toBe('true')
      expect(lib.working.settings.wait, bad).toBe(500)
    }
    await wait.setValue('0')
    expect(wrapper.find('#wait-error').exists()).toBe(false)
    expect(lib.working.settings.wait).toBe(0)
  })

  it('a failed preset export is shown as an error', async () => {
    vi.mocked(api.exportExchange).mockRejectedValue('cannot save the file: denied')
    useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[aria-label="Manage preset"]').trigger('keydown', { key: 'Enter' })
    await flushPromises()
    const item = [...document.body.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (i) => i.textContent?.trim() === 'Export…',
    )!
    item.click()
    await flushPromises()
    const alert = wrapper.get('[role="alert"]')
    expect(alert.text()).toBe('The export failed: cannot save the file: denied')
    expect(alert.classes()).toContain('text-destructive')
  })

  it('an unusable own browser is flagged while collapsed', async () => {
    vi.mocked(api.probeBrowser).mockRejectedValue('no')
    const lib = useTestLibrary()
    lib.browser = { mode: 'custom', path: '/nope' }
    const wrapper = mountI18n(AdvancedSettings)
    await flushPromises()
    expect(wrapper.get('[data-testid="browser-warning"]').text()).toBe(
      'No browser could be started from this path.',
    )
    // Open, the setting itself says so; the warning under the toggle goes.
    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    expect(wrapper.find('[data-testid="browser-warning"]').exists()).toBe(false)

    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    lib.browser = { mode: 'builtin' }
    await flushPromises()
    expect(wrapper.find('[data-testid="browser-warning"]').exists()).toBe(false)
  })

  it('preset names stay unique', async () => {
    useTestLibrary()
    const wrapper = await mountOpen()
    await wrapper.get('[data-testid="preset-save"]').trigger('click')
    await nextTick()
    const name = document.body.querySelector<HTMLInputElement>('#save-name')!
    name.value = 'Team sites'
    name.dispatchEvent(new Event('input'))
    await nextTick()
    expect(document.body.textContent).toContain('This name is already taken.')
  })

  it('an output folder must be a full path', async () => {
    const lib = useTestLibrary()
    const wrapper = await mountOpen()
    const invalid = () => wrapper.emitted<[boolean]>('update:invalid')?.at(-1)?.[0]
    const message = 'Enter the full path of a folder, such as ~/Pictures/Shotix.'
    for (const out of ['shots', '']) {
      await wrapper.get('#out').setValue(out)
      expect(lib.working.settings.out).toBe(out)
      expect(invalid(), out).toBe(true)
      expect(wrapper.get('#out-error').text()).toBe(message)
      expect(wrapper.get('#out').attributes('aria-invalid')).toBe('true')
    }
    await wrapper.get('#out').setValue('~/shots')
    expect(invalid()).toBe(false)
    expect(wrapper.find('#out-error').exists()).toBe(false)

    // Also flagged while collapsed, and after a switch to settings that have one.
    await wrapper.get('#out').setValue('shots')
    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    expect(wrapper.get('[data-testid="settings-warning"]').text()).toBe(message)
    lib.working.settings.out = '/pics/Shotix'
    await nextTick()
    expect(invalid()).toBe(false)
    expect(wrapper.find('[data-testid="settings-warning"]').exists()).toBe(false)
  })

  it('checks the output folder by the rules of the system the app runs on', async () => {
    useTestLibrary()
    const wrapper = await mountOpen()
    const invalid = () => wrapper.emitted<[boolean]>('update:invalid')?.at(-1)?.[0]
    pathStyle.value = 'windows'
    await wrapper.get('#out').setValue('/pics/Shotix')
    expect(invalid()).toBe(true)
    await wrapper.get('#out').setValue('C:\\pics\\Shotix')
    expect(invalid()).toBe(false)
    pathStyle.value = 'unix'
    await nextTick()
    expect(invalid()).toBe(true)
    await wrapper.get('#out').setValue('/pics/Shotix')
    expect(invalid()).toBe(false)
  })

  it('reports an invalid wait or cookie field, also while collapsed', async () => {
    useTestLibrary()
    const wrapper = await mountOpen()
    const invalid = () => wrapper.emitted<[boolean]>('update:invalid')?.at(-1)?.[0]
    await wrapper.get('#cookies').setValue('novalue')
    expect(invalid()).toBe(true)
    await wrapper.get('#cookies').setValue('a=1')
    expect(invalid()).toBe(false)
    await wrapper.get('#wait').setValue('1.5')
    expect(invalid()).toBe(true)

    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    expect(wrapper.get('[data-testid="settings-warning"]').text()).toBe(
      'Enter a whole number of milliseconds (0 or more).',
    )
  })
})
