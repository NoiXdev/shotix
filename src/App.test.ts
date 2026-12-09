import { DEFAULT_UI_LABELS, type UiLabels } from '@noix-dev/brix-core'
import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick, type ComputedRef } from 'vue'
import App from './App.vue'
import AppHeader from './components/AppHeader.vue'
import {
  BRIX_LABEL_KEYS,
  LANGUAGES,
  brixCatalogue,
  brixLabels,
  i18n,
  menuLabels,
  type Lang,
} from './i18n'
import * as api from './lib/api'
import { pathStyle } from './lib/platform'
import type { LoadOutcome, LoadResult, Summary } from './lib/types'
import { useLibrary } from './lib/useLibrary'
import { mountI18n, testLibrary, testSettings, testSummary } from './test/fixtures'

vi.mock('./lib/api')

enableAutoUnmount(afterEach)

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.fitWindow).mockResolvedValue()
  vi.mocked(api.onEngineEvent).mockResolvedValue(() => {})
  vi.mocked(api.onCloseRequested).mockResolvedValue(() => {})
  vi.mocked(api.ensureBrowser).mockResolvedValue('/data/browser/chrome')
  vi.mocked(api.checkUpdate).mockResolvedValue(null)
  vi.mocked(api.appVersion).mockResolvedValue('1.2.1')
  vi.mocked(api.setMenuLabels).mockResolvedValue()
  vi.mocked(api.setAlwaysOnTop).mockResolvedValue()
  vi.mocked(api.platform).mockResolvedValue('macos')
  localStorage.clear()
  useLibrary().lib.value = null
})

afterEach(() => {
  i18n.global.locale.value = 'en'
  vi.restoreAllMocks()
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

  it('asks the backend for its system, whose rules the output folder follows', async () => {
    vi.mocked(api.platform).mockResolvedValue('windows')
    await mountApp()
    expect(pathStyle.value).toBe('windows')
  })

  it('names the menu items in the UI language', async () => {
    const wrapper = await mountApp(withLanguage('de'))
    expect(api.setMenuLabels).toHaveBeenLastCalledWith(menuLabels('de'))
    expect(vi.mocked(api.setMenuLabels).mock.lastCall![0]).toMatchObject({
      quit: 'Shotix beenden',
      file: 'Ablage',
    })
    wrapper.findComponent(AppHeader).vm.$emit('update:modelValue', 'fr')
    await flushPromises()
    expect(api.setMenuLabels).toHaveBeenLastCalledWith(menuLabels('fr'))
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
    // The visible part of the web view: on macOS the title bar covers the rest.
    vi.spyOn(window, 'innerHeight', 'get').mockReturnValue(568)
    try {
      await mountApp()
      vi.useFakeTimers()
      observed!([], {} as ResizeObserver)
      observed!([], {} as ResizeObserver)
      await vi.advanceTimersByTimeAsync(49)
      expect(api.fitWindow).not.toHaveBeenCalled()
      await vi.advanceTimersByTimeAsync(1)
      expect(api.fitWindow).toHaveBeenCalledTimes(1)
      expect(api.fitWindow).toHaveBeenCalledWith(812, 568)
    } finally {
      vi.useRealTimers()
      vi.unstubAllGlobals()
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

  it('run disabled while setup', async () => {
    let ready!: (path: string) => void
    vi.mocked(api.ensureBrowser).mockReturnValue(new Promise((r) => (ready = r)))
    const wrapper = await mountApp()
    expect(api.ensureBrowser).toHaveBeenCalledTimes(1)
    expect(wrapper.get('[data-testid="browser-setup"]').text()).toContain('Setting up the browser')
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeDefined()

    ready('/data/browser/chrome')
    await flushPromises()
    expect(wrapper.find('[data-testid="browser-setup"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeUndefined()
  })

  it('run disabled while the library loads', async () => {
    vi.mocked(api.loadLibrary).mockReturnValue(new Promise(() => {}))
    const wrapper = mountI18n(App)
    await flushPromises()
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeDefined()
    expect(api.ensureBrowser).not.toHaveBeenCalled()
  })

  it('speaks the system language while the library loads, then the saved one', async () => {
    vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-DE')
    let loaded!: (result: LoadResult) => void
    vi.mocked(api.loadLibrary).mockReturnValue(new Promise((r) => (loaded = r)))
    const wrapper = mountI18n(App)
    await flushPromises()
    expect(wrapper.get('[data-testid="run"]').text()).toContain('Screenshots machen')
    expect(document.documentElement.lang).toBe('de')

    loaded({ ...withLanguage('pl'), outcome: 'loaded' })
    await flushPromises()
    expect(wrapper.get('[data-testid="run"]').text()).toContain('Zrób zrzuty ekranu')
    // Detecting the language is no choice of the user's: nothing is stored.
    expect(useLibrary().lib.value!.language).toBe('pl')
  })

  it('run disabled while a settings field is invalid', async () => {
    localStorage.setItem('shotix.advanced-open', '1')
    const wrapper = await mountApp()
    const run = () => wrapper.get('[data-testid="run"]').attributes('disabled')
    expect(run()).toBeUndefined()
    await wrapper.get('#cookies').setValue('novalue')
    expect(run()).toBeDefined()
    await wrapper.get('#cookies').setValue('a=1')
    expect(run()).toBeUndefined()
    await wrapper.get('#out').setValue('shots')
    expect(run()).toBeDefined()
    await wrapper.get('#out').setValue('~/shots')
    expect(run()).toBeUndefined()
    await wrapper.get('#wait').setValue('-5')
    expect(run()).toBeDefined()

    // Collapsed, the reason still shows.
    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    expect(wrapper.get('[data-testid="settings-warning"]').text()).toBe(
      'Enter a whole number of milliseconds (0 or more).',
    )
  })

  it('an own browser needs no set-up', async () => {
    const library = testLibrary()
    library.browser = { mode: 'custom', path: '/opt/chrome' }
    vi.mocked(api.probeBrowser).mockResolvedValue('Chrome 131')
    const wrapper = await mountApp({ library })
    expect(api.ensureBrowser).not.toHaveBeenCalled()
    expect(wrapper.find('[data-testid="browser-setup"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeUndefined()

    // Back to the built-in browser, it is set up.
    useLibrary().lib.value!.browser = { mode: 'builtin' }
    await flushPromises()
    expect(api.ensureBrowser).toHaveBeenCalledTimes(1)
  })

  it('a switch to the built-in browser during a run sets it up after the run', async () => {
    const library = testLibrary()
    library.browser = { mode: 'custom', path: '/opt/chrome' }
    vi.mocked(api.probeBrowser).mockResolvedValue('Chrome 131')
    let finish!: (s: Summary) => void
    vi.mocked(api.runShoot).mockReturnValue(new Promise((r) => (finish = r)))
    const wrapper = await mountApp({ library })
    await wrapper.get('[data-testid="run"]').trigger('click')
    useLibrary().lib.value!.browser = { mode: 'builtin' }
    await flushPromises()
    expect(api.ensureBrowser).not.toHaveBeenCalled()

    let ready!: (path: string) => void
    vi.mocked(api.ensureBrowser).mockReturnValue(new Promise((r) => (ready = r)))
    finish(testSummary())
    await flushPromises()
    expect(api.ensureBrowser).toHaveBeenCalledTimes(1)
    // The finished run stays in view while the browser is set up.
    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('4 of 4 images done')
    ready('/data/browser/chrome')
    await flushPromises()
    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('4 of 4 images done')
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeUndefined()
  })

  it('no update check after unmounting before the library loaded', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    try {
      let loaded!: (r: LoadResult) => void
      vi.mocked(api.loadLibrary).mockReturnValue(new Promise((r) => (loaded = r)))
      const wrapper = mountI18n(App)
      await flushPromises()
      wrapper.unmount()
      loaded({ library: testLibrary(), outcome: 'loaded' })
      await flushPromises()
      expect(vi.getTimerCount()).toBe(0)
      expect(api.checkUpdate).not.toHaveBeenCalled()
    } finally {
      vi.useRealTimers()
    }
  })

  it('setup_error_offers_retry', async () => {
    vi.mocked(api.ensureBrowser).mockRejectedValueOnce({
      code: 'failed',
      message: 'cannot provide the browser: offline',
    })
    const wrapper = await mountApp()
    const box = wrapper.get('[data-testid="browser-setup"]')
    expect(box.get('[role="alert"]').text()).toContain('The browser could not be set up.')
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeDefined()

    await box.get('[data-testid="setup-retry"]').trigger('click')
    await flushPromises()
    expect(api.ensureBrowser).toHaveBeenCalledTimes(2)
    expect(wrapper.find('[data-testid="browser-setup"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeUndefined()
  })

  it('runs the working URLs with the working settings', async () => {
    vi.mocked(api.runShoot).mockResolvedValue(testSummary())
    const wrapper = await mountApp()
    await wrapper.get('[data-testid="run"]').trigger('click')
    await flushPromises()
    expect(api.runShoot).toHaveBeenCalledWith(
      ['https://example.com/', 'https://example.com/about/'],
      testSettings(),
      'Relaunch',
    )
    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('4 of 4 images done')
  })

  it('runs without a name when no collection is loaded', async () => {
    vi.mocked(api.runShoot).mockResolvedValue(testSummary())
    const library = testLibrary()
    library.working.collectionId = null
    const wrapper = await mountApp({ library })
    await wrapper.get('[data-testid="run"]').trigger('click')
    await flushPromises()
    expect(api.runShoot).toHaveBeenCalledWith(expect.any(Array), testSettings(), null)
  })

  it('keeps the window on top as the library says', async () => {
    vi.mocked(api.setAlwaysOnTop).mockResolvedValue()
    const library = testLibrary()
    library.alwaysOnTop = true
    const wrapper = await mountApp({ library })
    expect(api.setAlwaysOnTop).toHaveBeenCalledWith(true)
    await wrapper.get('[data-testid="advanced-toggle"]').trigger('click')
    await wrapper.get('[data-testid="always-on-top"]').trigger('click')
    await flushPromises()
    expect(api.setAlwaysOnTop).toHaveBeenLastCalledWith(false)
  })

  it('leaves the window as it is until the library has loaded', async () => {
    let loaded!: (result: LoadResult) => void
    vi.mocked(api.loadLibrary).mockReturnValue(new Promise((r) => (loaded = r)))
    mountI18n(App)
    await flushPromises()
    expect(api.setAlwaysOnTop).not.toHaveBeenCalled()

    const library = testLibrary()
    library.alwaysOnTop = true
    loaded({ library, outcome: 'loaded' })
    await flushPromises()
    expect(api.setAlwaysOnTop).toHaveBeenCalledTimes(1)
    expect(api.setAlwaysOnTop).toHaveBeenCalledWith(true)
  })

  it('keyboard shortcut starts run', async () => {
    vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (X11; Linux x86_64)')
    vi.mocked(api.runShoot).mockResolvedValue(testSummary())
    await mountApp()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true }))
    await flushPromises()
    expect(api.runShoot).toHaveBeenCalledTimes(1)
  })

  it('update notice shows and dismiss persists version', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    try {
      const release = { version: '1.3.0', url: 'https://example.com/releases/1.3.0' }
      vi.mocked(api.checkUpdate).mockResolvedValue(release)
      vi.mocked(api.openUrl).mockResolvedValue()
      const wrapper = await mountApp()
      expect(api.checkUpdate).toHaveBeenCalledTimes(1)
      const notice = wrapper.get('[data-testid="update-notice"]')
      expect(notice.get('[data-testid="update-title"]').text()).toBe('Version 1.3.0 is out')
      expect(notice.get('[data-testid="update-text"]').text()).toBe('You are on 1.2.1.')

      await notice.get('[data-testid="update-reload"]').trigger('click')
      expect(api.openUrl).toHaveBeenCalledWith(release.url)

      await notice.get('[data-testid="update-dismiss"]').trigger('click')
      expect(wrapper.find('[data-testid="update-notice"]').exists()).toBe(false)
      expect(useLibrary().lib.value!.dismissedUpdate).toBe('1.3.0')

      // Checked again every 24 hours; a dismissed version stays away.
      await vi.advanceTimersByTimeAsync(24 * 60 * 60 * 1000)
      await flushPromises()
      expect(api.checkUpdate).toHaveBeenCalledTimes(2)
      expect(wrapper.find('[data-testid="update-notice"]').exists()).toBe(false)
    } finally {
      vi.useRealTimers()
    }
  })

  it('saves pending changes before the window closes', async () => {
    let onClose: (() => Promise<void>) | undefined
    vi.mocked(api.onCloseRequested).mockImplementation(async (cb) => {
      onClose = cb
      return () => {}
    })
    let saved!: () => void
    vi.mocked(api.saveLibrary).mockImplementation(
      () => new Promise<boolean>((r) => (saved = () => r(true))),
    )
    await mountApp()
    useLibrary().lib.value!.working.urls = 'https://last-edit.test/'
    await nextTick()

    let closed = false
    const closing = onClose!().then(() => (closed = true))
    await flushPromises()
    expect(api.saveLibrary).toHaveBeenCalledTimes(1)
    expect(vi.mocked(api.saveLibrary).mock.calls[0][0].working.urls).toBe('https://last-edit.test/')
    // The window closes only once the save has reached the backend.
    expect(closed).toBe(false)
    saved()
    await closing
    expect(closed).toBe(true)
  })
})
