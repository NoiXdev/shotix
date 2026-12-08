import { DEFAULT_UI_LABELS, type UiLabels } from '@noix-dev/brix-core'
import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick, type ComputedRef } from 'vue'
import App from './App.vue'
import AppHeader from './components/AppHeader.vue'
import { BRIX_LABEL_KEYS, LANGUAGES, brixCatalogue, brixLabels, i18n, type Lang } from './i18n'
import * as api from './lib/api'
import type { LoadOutcome, LoadResult } from './lib/types'
import { useLibrary } from './lib/useLibrary'
import { mountI18n, testLibrary } from './test/fixtures'

vi.mock('./lib/api')

enableAutoUnmount(afterEach)

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.fitWindow).mockResolvedValue()
  localStorage.clear()
  useLibrary().lib.value = null
})

afterEach(() => {
  i18n.global.locale.value = 'en'
})

async function mountApp(result: Partial<LoadResult> = {}) {
  vi.mocked(api.loadLibrary).mockResolvedValue({
    library: testLibrary(),
    outcome: 'loaded' as LoadOutcome,
    ...result,
  })
  const wrapper = mountI18n(App)
  await flushPromises()
  return wrapper
}

function withLanguage(lang: Lang) {
  const library = testLibrary()
  library.language = lang
  return { library }
}

describe('App', () => {
  it('brix labels are localised in all four languages', async () => {
    for (const lang of LANGUAGES) {
      const wrapper = await mountApp(withLanguage(lang))
      const t = i18n.global.t
      const expected = { ...brixCatalogue(lang), ...brixLabels(t, { v: '', current: '' }) }

      // What every brix component in the main window receives.
      // `provides` is internal to Vue: a child sees what its ancestors provide.
      const { provides } = wrapper.findComponent(AppHeader).vm.$ as unknown as {
        provides: Record<symbol, unknown>
      }
      const labels = (provides[Symbol.for('noix.brix.ui-labels')] as ComputedRef<UiLabels>).value
      for (const key of BRIX_LABEL_KEYS) {
        expect(labels[key], `${lang}.${key}`).toBe(expected[key])
        if (lang === 'pl' || lang === 'fr') {
          expect(labels[key], `${lang}.${key}`).not.toBe(DEFAULT_UI_LABELS[key])
        }
      }

      // And what a rendered dialog shows.
      useLibrary().lib.value!.working.urls = 'https://changed.test/'
      await nextTick()
      await wrapper.get('[data-testid="collection-save"]').trigger('click')
      await nextTick()
      const close = document.body.querySelector('[data-testid="dialog-close"]')!
      expect(close.getAttribute('aria-label'), lang).toBe(t('close'))
      if (lang === 'pl' || lang === 'fr') {
        for (const key of BRIX_LABEL_KEYS) {
          expect(document.body.innerHTML, `${lang}.${key}`).not.toContain(
            `"${DEFAULT_UI_LABELS[key]}"`,
          )
        }
      }
      wrapper.unmount()
      useLibrary().lib.value = null
    }
  })

  it('takes the saved language, else the system one, and stores a change', async () => {
    let wrapper = await mountApp(withLanguage('pl'))
    expect(wrapper.text()).toContain('Rozmiary')
    expect(document.documentElement.lang).toBe('pl')
    wrapper.unmount()
    useLibrary().lib.value = null

    vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-AT')
    wrapper = await mountApp()
    expect(wrapper.text()).toContain('Größen')

    wrapper.findComponent(AppHeader).vm.$emit('update:modelValue', 'fr')
    await nextTick()
    expect(useLibrary().lib.value!.language).toBe('fr')
    expect(wrapper.text()).toContain('Tailles')
  })

  it('shows the read-only and recovery notices', async () => {
    let wrapper = await mountApp({ outcome: 'too-new' })
    expect(wrapper.get('[data-testid="library-notice"]').text()).toContain(
      'come from a newer version of Shotix',
    )
    wrapper.unmount()

    wrapper = await mountApp({ outcome: 'recovery-failed', error: 'permission denied' })
    expect(wrapper.get('[data-testid="library-notice"]').text()).toBe(
      'Your collections and presets could not be loaded: permission denied. Changes will not be saved.',
    )
    wrapper.unmount()

    wrapper = await mountApp({ outcome: 'recovered', movedTo: '/cfg/library.json.broken-1' })
    expect(wrapper.get('[data-testid="library-notice"]').text()).toContain(
      'The old file was kept as /cfg/library.json.broken-1.',
    )
    wrapper.unmount()

    wrapper = await mountApp()
    expect(wrapper.find('[data-testid="library-notice"]').exists()).toBe(false)
  })

  it('the window height follows the content', async () => {
    let observed: ResizeObserverCallback | undefined
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(cb: ResizeObserverCallback) {
          observed = cb
        }
        observe() {}
        disconnect() {}
      },
    )
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(812)
    try {
      await mountApp()
      vi.useFakeTimers()
      observed!([], {} as ResizeObserver)
      observed!([], {} as ResizeObserver)
      await vi.advanceTimersByTimeAsync(49)
      expect(api.fitWindow).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(1)
      expect(api.fitWindow).toHaveBeenCalledTimes(1)
      expect(api.fitWindow).toHaveBeenCalledWith(812)
    } finally {
      vi.useRealTimers()
      vi.unstubAllGlobals()
      vi.restoreAllMocks()
    }
  })

  it('shows a failed save', async () => {
    const wrapper = await mountApp()
    expect(wrapper.find('[data-testid="save-error"]').exists()).toBe(false)
    useLibrary().saveError.value = 'cannot save the library: disk full'
    await nextTick()
    const notice = wrapper.get('[data-testid="save-error"]')
    expect(notice.attributes('role')).toBe('alert')
    expect(notice.text()).toBe(
      'Your changes could not be saved: cannot save the library: disk full',
    )
    useLibrary().saveError.value = null
  })
})
