import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import * as api from '../lib/api'
import { mountI18n, useTestLibrary } from '../test/fixtures'
import AdvancedSettings from './AdvancedSettings.vue'

vi.mock('../lib/api')

enableAutoUnmount(afterEach)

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
})
