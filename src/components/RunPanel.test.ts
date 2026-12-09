import { enableAutoUnmount, flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ConfirmDialog } from '@noix-dev/brix-vue'
import { mount } from '@vue/test-utils'
import { effectScope, nextTick, type EffectScope } from 'vue'
import { i18n } from '../i18n'
import * as api from '../lib/api'
import { useRun, type Run } from '../lib/run'
import type { EngineEvent, Summary } from '../lib/types'
import {
  captureEngineEvents,
  mountI18n,
  stubAnimationFrames,
  testSettings,
  testShot as shot,
  testSummary as summary,
} from '../test/fixtures'
import RunPanel from './RunPanel.vue'

vi.mock('../lib/api')

enableAutoUnmount(afterEach)

let emit: (event: EngineEvent) => void
let frame: () => void
let scope: EffectScope

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.cancelShoot).mockResolvedValue()
  vi.mocked(api.reveal).mockResolvedValue()
  vi.mocked(api.openFolder).mockResolvedValue()
  emit = captureEngineEvents()
  frame = stubAnimationFrames()
})

afterEach(() => {
  scope.stop()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  i18n.global.locale.value = 'en'
})

async function mountPanel(disabled = false) {
  scope = effectScope()
  const run = scope.run(useRun)!
  const wrapper = mountI18n(RunPanel, { props: { run, disabled } })
  await flushPromises()
  return { wrapper, run }
}

/** Starts a run that stays in progress until `finish` is called. */
async function startRun(run: Run) {
  let finish!: (s: Summary) => void
  vi.mocked(api.runShoot).mockReturnValue(new Promise((r) => (finish = r)))
  const started = run.start(['https://example.com/'], testSettings(), null)
  await nextTick()
  return async (s: Summary) => {
    finish(s)
    await started
    await nextTick()
  }
}

function onMac(mac: boolean) {
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue(
    mac
      ? 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15'
      : 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36',
  )
}

describe('RunPanel', () => {
  it('shows the shortcut on the run button: ⌘↵ on macOS, Ctrl+↵ elsewhere', async () => {
    onMac(true)
    let { wrapper } = await mountPanel()
    const go = wrapper.get('[data-testid="run"]')
    expect(go.text()).toContain('Take screenshots')
    expect(go.findAll('kbd').map((k) => k.text())).toEqual(['⌘', '↵'])
    wrapper.unmount()
    scope.stop()

    onMac(false)
    ;({ wrapper } = await mountPanel())
    expect(
      wrapper
        .get('[data-testid="run"]')
        .findAll('kbd')
        .map((k) => k.text()),
    ).toEqual(['Ctrl', '↵'])
  })

  it('the run button asks to start, unless disabled', async () => {
    let { wrapper } = await mountPanel()
    await wrapper.get('[data-testid="run"]').trigger('click')
    expect(wrapper.emitted('start')).toHaveLength(1)
    wrapper.unmount()
    scope.stop()

    ;({ wrapper } = await mountPanel(true))
    expect(wrapper.get('[data-testid="run"]').attributes('disabled')).toBeDefined()
  })

  it('the shortcut asks to start with the platform modifier only', async () => {
    onMac(true)
    const { wrapper } = await mountPanel()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true }))
    expect(wrapper.emitted('start')).toBeUndefined()
    const shortcut = new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, cancelable: true })
    window.dispatchEvent(shortcut)
    expect(wrapper.emitted('start')).toHaveLength(1)
    expect(shortcut.defaultPrevented).toBe(true)

    await wrapper.setProps({ disabled: true })
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true }))
    expect(wrapper.emitted('start')).toHaveLength(1)
  })

  it('the shortcut stops listening when unmounted', async () => {
    onMac(false)
    const { wrapper } = await mountPanel()
    wrapper.unmount()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true }))
    expect(wrapper.emitted('start')).toBeUndefined()
  })

  it('while running: cancel, progress, the current shot and the rows', async () => {
    const { wrapper, run } = await mountPanel()
    await startRun(run)
    expect(wrapper.find('[data-testid="run"]').exists()).toBe(false)

    emit({ type: 'start', total: 4, out: '/pics/Shotix' })
    emit({ type: 'shot', ...shot(0) })
    emit({ type: 'ok', ...shot(1) })
    emit({ type: 'shot', ...shot(1, 4, { url: 'https://example.com/about/', theme: 'dark' }) })
    emit({ type: 'warn', message: 'a font did not load', ...shot(1) })
    frame()
    await nextTick()

    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('2 of 4 · about · 1520 · Dark')
    const bar = wrapper.get('[data-testid="run-progress"]')
    expect(bar.attributes('aria-valuenow')).toBe('25')
    expect(bar.get('i').attributes('style')).toContain('width: 25%')

    const rows = wrapper.findAll('[data-testid="run-row"]')
    expect(rows.map((r) => r.text())).toEqual([
      '✓ Home page · 1520 · Light',
      '! Home page · 1520 · Light: a font did not load',
    ])
    expect(rows[1].classes()).toContain('text-warning')

    await rows[0].get('button').trigger('click')
    expect(api.reveal).toHaveBeenCalledWith('/pics/Shotix/shot-1.png')
    await wrapper.get('[data-testid="open-folder"]').trigger('click')
    expect(api.openFolder).toHaveBeenCalledWith('/pics/Shotix')
    vi.mocked(api.openFolder).mockRejectedValueOnce('/pics/Shotix is no folder')
    await wrapper.get('[data-testid="open-folder"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe('Opening failed: /pics/Shotix is no folder')

    await wrapper.get('[data-testid="cancel"]').trigger('click')
    expect(api.cancelShoot).toHaveBeenCalledTimes(1)
  })

  it('when done: the count of images, failures in red', async () => {
    i18n.global.locale.value = 'de'
    const { wrapper, run } = await mountPanel()
    const finish = await startRun(run)
    emit({ type: 'start', total: 2, out: '/pics/Shotix' })
    emit({ type: 'ok', ...shot(1, 2) })
    emit({
      type: 'error',
      message: 'Timeout 60000 ms',
      ...shot(2, 2, { url: 'https://example.com/contact/' }),
    })
    await finish(summary({ total: 2, done: 2, failed: 1 }))

    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('1 von 2 Bildern fertig')
    expect(wrapper.get('[data-testid="run-progress"]').attributes('aria-valuenow')).toBe('100')
    const rows = wrapper.findAll('[data-testid="run-row"]')
    expect(rows[1].text()).toBe('✗ contact · 1520 · Hell: Timeout 60000 ms')
    expect(rows[1].classes()).toContain('text-destructive')
    expect(rows[1].find('button').exists()).toBe(false)
    expect(wrapper.get('[data-testid="run"]').text()).toContain('Screenshots machen')
  })

  it('a cancelled run says so, not as an error', async () => {
    const { wrapper, run } = await mountPanel()
    const finish = await startRun(run)
    emit({ type: 'ok', ...shot(1) })
    await finish(summary({ done: 1, aborted: true }))
    const status = wrapper.get('[data-testid="run-status"]')
    expect(status.text()).toBe('Cancelled · 1 of 4 images done')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
  })

  it('shows why a run did not start', async () => {
    const { wrapper, run } = await mountPanel()
    await run.start(['not a url'], testSettings(), null)
    await nextTick()
    expect(wrapper.get('[role="alert"]').text()).toBe('Not a valid URL: not a url')
  })

  it('long_runs_cap_rendered_rows', async () => {
    const { wrapper, run } = await mountPanel()
    await startRun(run)
    const total = 2003
    let done = 0
    emit({ type: 'start', total, out: '/pics/Shotix' })
    for (let i = 0; i < 2000; i++) {
      emit({ type: 'ok', ...shot(++done, total) })
      if (i % 700 === 0) emit({ type: 'error', message: 'failed', ...shot(++done, total) })
    }
    frame()
    await nextTick()
    const rows = wrapper.findAll('[data-testid="run-row"]')
    expect(rows).toHaveLength(203)
    expect(rows.filter((r) => r.text().startsWith('✗'))).toHaveLength(3)
  })

  it('a failed cancel shows its error', async () => {
    const { wrapper, run } = await mountPanel()
    await startRun(run)
    vi.mocked(api.cancelShoot).mockRejectedValue('cannot cancel the run')
    await wrapper.get('[data-testid="cancel"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The run could not be cancelled: cannot cancel the run',
    )
  })

  it('Ctrl is Strg in German', async () => {
    onMac(false)
    i18n.global.locale.value = 'de'
    const { wrapper } = await mountPanel()
    expect(
      wrapper
        .get('[data-testid="run"]')
        .findAll('kbd')
        .map((k) => k.text()),
    ).toEqual(['Strg', '↵'])
  })

  it('the shortcut waits while a dialog is open or text is being composed', async () => {
    onMac(true)
    const { wrapper } = await mountPanel()
    const dialog = document.createElement('div')
    dialog.setAttribute('role', 'dialog')
    document.body.append(dialog)
    try {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true }))
      expect(wrapper.emitted('start')).toBeUndefined()
    } finally {
      dialog.remove()
    }
    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Enter', metaKey: true, isComposing: true }),
    )
    expect(wrapper.emitted('start')).toBeUndefined()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true }))
    expect(wrapper.emitted('start')).toHaveLength(1)
  })

  it('a run that fails after some shots keeps its rows and says why', async () => {
    const { wrapper, run } = await mountPanel()
    let fail!: (e: unknown) => void
    vi.mocked(api.runShoot).mockReturnValue(new Promise((_, reject) => (fail = reject)))
    const started = run.start(['https://example.com/'], testSettings(), null)
    emit({ type: 'start', total: 4, out: '/pics/Shotix' })
    emit({ type: 'ok', ...shot(1) })
    fail('cannot start browser /opt/chrome: crashed')
    await started
    await nextTick()
    expect(wrapper.findAll('[data-testid="run-row"]')).toHaveLength(1)
    const status = wrapper.get('[data-testid="run-status"]')
    expect(status.text()).toBe(
      'The screenshots could not be taken: cannot start browser /opt/chrome: crashed',
    )
    expect(status.find('.text-destructive').exists()).toBe(true)
    // Said once, in the status line.
    expect(wrapper.text().match(/could not be taken/g)).toHaveLength(1)
  })

  it('a browser set-up after the run keeps the result in view', async () => {
    const { wrapper, run } = await mountPanel()
    const finish = await startRun(run)
    emit({ type: 'ok', ...shot(1, 1) })
    await finish(summary({ total: 1, done: 1 }))
    let ready!: (path: string) => void
    vi.mocked(api.ensureBrowser).mockReturnValue(new Promise((r) => (ready = r)))
    const setup = run.setup()
    await nextTick()
    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('1 of 1 image done')
    expect(wrapper.find('[data-testid="open-folder"]').exists()).toBe(true)
    ready('/data/browser/chrome')
    await setup
    expect(run.state.value).toBe('done')
  })

  it('the shortcut waits while a danger confirmation is open', async () => {
    onMac(true)
    const { wrapper } = await mountPanel()
    const confirm = mount(ConfirmDialog, {
      props: { open: true, title: 'Delete', tone: 'danger' },
      attachTo: document.body,
    })
    await flushPromises()
    expect(document.querySelector('[role="alertdialog"]')).not.toBeNull()
    try {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', metaKey: true }))
      expect(wrapper.emitted('start')).toBeUndefined()
    } finally {
      confirm.unmount()
    }
  })

  it('a validation error after a failed run takes the status line', async () => {
    const { wrapper, run } = await mountPanel()
    let fail!: (e: unknown) => void
    vi.mocked(api.runShoot).mockReturnValue(new Promise((_, reject) => (fail = reject)))
    const started = run.start(['https://example.com/'], testSettings(), null)
    emit({ type: 'ok', ...shot(1) })
    fail('crashed')
    await started
    await run.start(['not a url'], testSettings(), null)
    await nextTick()
    expect(wrapper.get('[data-testid="run-status"]').text()).toBe('Not a valid URL: not a url')
    expect(wrapper.text().match(/Not a valid URL/g)).toHaveLength(1)
    expect(wrapper.findAll('[data-testid="run-row"]')).toHaveLength(1)
  })
})
