import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '../lib/api'
import { mountI18n } from '../test/fixtures'
import BrowserSetting from './BrowserSetting.vue'

vi.mock('../lib/api')

enableAutoUnmount(afterEach)

beforeEach(() => vi.resetAllMocks())

describe('BrowserSetting', () => {
  it('BrowserSetting probes and shows version', async () => {
    vi.mocked(api.probeBrowser).mockResolvedValue('Google Chrome 131.0.6778.86')
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '/Applications/Chrome' } },
    })
    await flushPromises()
    expect(api.probeBrowser).toHaveBeenCalledWith('/Applications/Chrome')
    expect(wrapper.get('[data-testid="browser-status"]').text()).toBe(
      'Found: Google Chrome 131.0.6778.86',
    )
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)

    // A changed path is probed again.
    vi.mocked(api.probeBrowser).mockResolvedValue('Chromium 140')
    const input = wrapper.get<HTMLInputElement>('#browser-path')
    await input.setValue('/opt/chromium')
    await input.trigger('change')
    expect(wrapper.emitted('update:modelValue')).toEqual([
      [{ mode: 'custom', path: '/opt/chromium' }],
    ])
    await wrapper.setProps({ modelValue: { mode: 'custom', path: '/opt/chromium' } })
    await flushPromises()
    expect(api.probeBrowser).toHaveBeenLastCalledWith('/opt/chromium')
    expect(wrapper.get('[data-testid="browser-status"]').text()).toBe('Found: Chromium 140')
  })

  it('BrowserSetting invalid path shows error', async () => {
    vi.mocked(api.probeBrowser).mockRejectedValue('cannot start the browser: not found')
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '/nope' } },
    })
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe('No browser could be started from this path.')
  })

  it('an empty path is shown as invalid, without probing', async () => {
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '' } },
    })
    await flushPromises()
    expect(api.probeBrowser).not.toHaveBeenCalled()
    expect(wrapper.get('[role="alert"]').text()).toBe('No browser could be started from this path.')
  })

  it('choosing own prefills the first detected browser', async () => {
    vi.mocked(api.detectBrowsers).mockResolvedValue(['/found/chrome', '/found/edge'])
    const wrapper = mountI18n(BrowserSetting, { props: { modelValue: { mode: 'builtin' } } })
    expect(wrapper.find('#browser-path').exists()).toBe(false)
    expect(api.probeBrowser).not.toHaveBeenCalled()

    await wrapper.get('[data-testid="browser-custom"]').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toEqual([
      [{ mode: 'custom', path: '/found/chrome' }],
    ])
  })

  it('Choose … takes the picked browser', async () => {
    vi.mocked(api.probeBrowser).mockResolvedValue('Chrome 1')
    vi.mocked(api.pickBrowser).mockResolvedValue('/picked/chrome')
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '/old' } },
    })
    await wrapper.get('[data-testid="browser-pick"]').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toEqual([
      [{ mode: 'custom', path: '/picked/chrome' }],
    ])
  })

  it('a failed Choose … shows why', async () => {
    vi.mocked(api.probeBrowser).mockResolvedValue('Chrome 1')
    vi.mocked(api.pickBrowser).mockRejectedValue('the dialog could not be opened')
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '/old' } },
    })
    await flushPromises()
    await wrapper.get('[data-testid="browser-pick"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The selection failed: the dialog could not be opened',
    )
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  })

  it('reports whether the own browser is unusable', async () => {
    vi.mocked(api.probeBrowser).mockRejectedValue('no')
    const wrapper = mountI18n(BrowserSetting, {
      props: { modelValue: { mode: 'custom', path: '/nope' } },
    })
    await flushPromises()
    expect(wrapper.emitted('update:invalid')!.at(-1)).toEqual([true])
    await wrapper.setProps({ modelValue: { mode: 'builtin' } })
    await flushPromises()
    expect(wrapper.emitted('update:invalid')!.at(-1)).toEqual([false])
  })
})
