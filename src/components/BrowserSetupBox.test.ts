import { enableAutoUnmount } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import { i18n } from '../i18n'
import { mountI18n } from '../test/fixtures'
import BrowserSetupBox from './BrowserSetupBox.vue'

enableAutoUnmount(afterEach)

afterEach(() => {
  i18n.global.locale.value = 'en'
})

describe('BrowserSetupBox', () => {
  it('shows the download in MB with a progress bar', async () => {
    const wrapper = mountI18n(BrowserSetupBox, {
      props: { download: { received: 64_200_000, total: 151_000_000 }, error: null },
    })
    expect(wrapper.text()).toContain('Setting up the browser')
    expect(wrapper.text()).toContain('Only on first launch. After that it starts right away.')
    expect(wrapper.get('[data-testid="setup-size"]').text()).toBe('64 / 151 MB')
    const bar = wrapper.get('[role="progressbar"]')
    expect(bar.attributes('aria-valuenow')).toBe('43')
    expect(bar.get('i').attributes('style')).toContain('width: 43%')

    // Without a known size, only what arrived so far; French says Mo.
    i18n.global.locale.value = 'fr'
    await wrapper.setProps({ download: { received: 3_000_000, total: null } })
    expect(wrapper.get('[data-testid="setup-size"]').text()).toBe('3 Mo')
    expect(wrapper.get('[role="progressbar"]').attributes('aria-valuenow')).toBeUndefined()

    // Before the first progress there is no size yet.
    await wrapper.setProps({ download: null })
    expect(wrapper.find('[data-testid="setup-size"]').exists()).toBe(false)
  })

  it('a failure shows the reason and offers a retry', async () => {
    const wrapper = mountI18n(BrowserSetupBox, {
      props: { download: null, error: 'cannot provide the browser: connection refused' },
    })
    const alert = wrapper.get('[role="alert"]')
    expect(alert.text()).toContain('The browser could not be set up.')
    expect(alert.text()).toContain('cannot provide the browser: connection refused')
    expect(wrapper.find('[role="progressbar"]').exists()).toBe(false)
    await wrapper.get('[data-testid="setup-retry"]').trigger('click')
    expect(wrapper.emitted('retry')).toHaveLength(1)
  })
})
