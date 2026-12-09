import { flushPromises } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, type EffectScope } from 'vue'
import {
  captureEngineEvents,
  stubAnimationFrames,
  testSettings,
  testShot as shot,
  testSummary as summary,
} from '../test/fixtures'
import * as api from './api'
import { MAX_OK_ROWS, pageName, useRun, validateRun, type Run } from './run'
import type { EngineEvent, Summary } from './types'

vi.mock('./api')

let emit: (event: EngineEvent) => void
let frame: () => void
let scope: EffectScope | undefined

beforeEach(() => {
  vi.resetAllMocks()
  emit = captureEngineEvents()
  frame = stubAnimationFrames()
})

afterEach(() => {
  scope?.stop()
  scope = undefined
  vi.unstubAllGlobals()
})

async function create(): Promise<Run> {
  scope = effectScope()
  const run = scope.run(useRun)!
  await flushPromises()
  return run
}

/** A run that stays in progress until `finish` is called. */
function pendingRun() {
  let finish!: (s: Summary) => void
  let fail!: (e: unknown) => void
  vi.mocked(api.runShoot).mockReturnValue(
    new Promise((resolve, reject) => {
      finish = resolve
      fail = reject
    }),
  )
  return { finish: (s: Summary) => finish(s), fail: (e: unknown) => fail(e) }
}

const URLS = ['https://example.com/', 'https://example.com/about/']

describe('validateRun', () => {
  it('start validates inputs', async () => {
    const run = await create()
    const settings = testSettings()

    await run.start([], settings, null)
    expect(run.message.value).toEqual({ key: 'noUrl' })

    await run.start(['https://ok.test/', 'not a url'], settings, null)
    expect(run.message.value).toEqual({ key: 'invalidUrl', params: { url: 'not a url' } })

    await run.start(URLS, testSettings({ sizes: [] }), null)
    expect(run.message.value).toEqual({ key: 'noSize' })

    await run.start(URLS, testSettings({ themes: [] }), null)
    expect(run.message.value).toEqual({ key: 'noTheme' })

    expect(api.runShoot).not.toHaveBeenCalled()
    expect(run.state.value).toBe('idle')

    // Valid input clears the message and runs.
    vi.mocked(api.runShoot).mockResolvedValue(summary())
    await run.start(URLS, settings, 'Shop')
    expect(run.message.value).toBeNull()
    expect(api.runShoot).toHaveBeenCalledWith(URLS, settings, 'Shop')

    await run.start(URLS, settings, null)
    expect(api.runShoot).toHaveBeenLastCalledWith(URLS, settings, null)
  })

  it('checks URLs as the core reads them: the scheme is optional', () => {
    const s = testSettings()
    expect(validateRun(['example.com/about'], s)).toBeNull()
    expect(validateRun(['HTTP://example.com'], s)).toBeNull()
    expect(validateRun(['https://exa mple.com'], s)).toEqual({
      key: 'invalidUrl',
      params: { url: 'https://exa mple.com' },
    })
    // The URL check comes before the size check.
    expect(validateRun(['http://'], testSettings({ sizes: [] }))?.key).toBe('invalidUrl')
  })
})

describe('pageName', () => {
  it('mirrors the core slug, with null for the home page', () => {
    expect(pageName('https://example.com/')).toBeNull()
    expect(pageName('https://example.com/about/')).toBe('about')
    expect(pageName('https://example.com/Shop/Checkout_Step-2/')).toBe('shop-checkout-step-2')
    expect(pageName('https://example.com/?q=1')).toBeNull()
  })
})

describe('useRun', () => {
  it('events drive progress and rows', async () => {
    const run = await create()
    const pending = pendingRun()
    const started = run.start(URLS, testSettings(), null)
    expect(run.state.value).toBe('running')

    emit({ type: 'start', total: 4, out: '/pics/Shotix' })
    emit({ type: 'shot', ...shot(0) })
    frame()
    expect(run.out.value).toBe('/pics/Shotix')
    expect(run.current.value).toEqual(shot(0))
    expect(run.progress.value).toBe(0)

    emit({ type: 'ok', ...shot(1) })
    emit({ type: 'shot', ...shot(1, 4, { url: 'https://example.com/about/' }) })
    emit({ type: 'warn', message: 'a font did not load', ...shot(1) })
    emit({ type: 'error', message: 'Timeout 60000 ms', ...shot(2) })
    // Coalesced: nothing changes before the next frame.
    expect(run.rows.value).toHaveLength(0)
    expect(run.progress.value).toBe(0)
    frame()
    expect(run.rows.value.map((r) => r.kind)).toEqual(['ok', 'warn', 'error'])
    expect(run.rows.value[1].message).toBe('a font did not load')
    expect(run.rows.value[2].message).toBe('Timeout 60000 ms')
    expect(run.progress.value).toBe(0.5)
    expect(run.current.value?.url).toBe('https://example.com/about/')

    // The end applies at once, without waiting for a frame.
    emit({ type: 'ok', ...shot(3) })
    emit({ type: 'end', ...summary({ done: 3, failed: 1, total: 4 }) })
    expect(run.state.value).toBe('done')
    expect(run.rows.value).toHaveLength(4)
    expect(run.summary.value).toEqual(summary({ done: 3, failed: 1, total: 4 }))
    expect(run.current.value).toBeNull()

    pending.finish(summary({ done: 3, failed: 1, total: 4 }))
    await started
    expect(run.state.value).toBe('done')
  })

  it('caps the rows: the last ok rows and every problem', async () => {
    const run = await create()
    pendingRun()
    void run.start(URLS, testSettings(), null)
    const total = 2003
    let done = 0
    for (let i = 0; i < 2000; i++) {
      emit({ type: 'ok', ...shot(++done, total, { file: `/ok-${i}.png` }) })
      if (i === 5 || i === 1000 || i === 1999) {
        emit({ type: 'error', message: `failed ${i}`, ...shot(++done, total) })
      }
    }
    frame()
    const rows = run.rows.value
    expect(rows).toHaveLength(MAX_OK_ROWS + 3)
    expect(rows.filter((r) => r.kind === 'error').map((r) => r.message)).toEqual([
      'failed 5',
      'failed 1000',
      'failed 1999',
    ])
    const ok = rows.filter((r) => r.kind === 'ok')
    expect(ok[0].shot.file).toBe('/ok-1800.png')
    expect(ok.at(-1)!.shot.file).toBe('/ok-1999.png')
    // In the order they happened.
    expect(rows.map((r) => r.id)).toEqual([...rows.map((r) => r.id)].sort((a, b) => a - b))
  })

  it('cancel calls api', async () => {
    const run = await create()
    const pending = pendingRun()
    vi.mocked(api.cancelShoot).mockResolvedValue()
    const started = run.start(URLS, testSettings(), null)
    await run.cancel()
    expect(api.cancelShoot).toHaveBeenCalledTimes(1)

    // A cancelled run ends as an aborted summary, not as an error.
    pending.finish(summary({ done: 1, aborted: true }))
    await started
    expect(run.state.value).toBe('done')
    expect(run.summary.value?.aborted).toBe(true)
    expect(run.message.value).toBeNull()
  })

  it('a failed run reports its error, busy in words', async () => {
    const run = await create()
    vi.mocked(api.runShoot).mockRejectedValue('busy')
    await run.start(URLS, testSettings(), null)
    expect(run.message.value).toEqual({ key: 'busy' })
    expect(run.state.value).toBe('idle')

    vi.mocked(api.runShoot).mockRejectedValue('cannot create the output folder')
    await run.start(URLS, testSettings(), null)
    expect(run.message.value).toEqual({
      key: 'runFailed',
      params: { error: 'cannot create the output folder' },
    })
  })

  it('sets up the browser, showing the download', async () => {
    const run = await create()
    let ready!: (path: string) => void
    vi.mocked(api.ensureBrowser).mockReturnValue(new Promise((r) => (ready = r)))
    const setup = run.setup()
    expect(run.state.value).toBe('setup')
    expect(run.builtinReady.value).toBe(false)

    emit({ type: 'browser-download', received: 64_000_000, total: 151_000_000 })
    frame()
    expect(run.download.value).toEqual({ received: 64_000_000, total: 151_000_000 })

    ready('/data/browser/chrome')
    await setup
    expect(run.state.value).toBe('idle')
    expect(run.builtinReady.value).toBe(true)
    expect(run.download.value).toBeNull()
  })

  it('a failed setup offers a retry; a cancelled one is no failure', async () => {
    const run = await create()
    vi.mocked(api.ensureBrowser).mockRejectedValue({
      code: 'failed',
      message: 'cannot provide the browser: connection refused',
    })
    await run.setup()
    expect(run.state.value).toBe('setup-error')
    expect(run.setupError.value).toBe('cannot provide the browser: connection refused')
    expect(run.builtinReady.value).toBe(false)

    // Told apart by the code, not the words.
    vi.mocked(api.ensureBrowser).mockRejectedValue({
      code: 'failed',
      message: 'cannot provide the browser: download cancelled by the server',
    })
    await run.setup()
    expect(run.state.value).toBe('setup-error')

    vi.mocked(api.ensureBrowser).mockRejectedValue({ code: 'cancelled', message: 'whatever' })
    await run.setup()
    expect(run.state.value).toBe('idle')
    expect(run.setupError.value).toBeNull()
    expect(run.builtinReady.value).toBe(false)

    // Anything else (an IPC failure) is shown as it is.
    vi.mocked(api.ensureBrowser).mockRejectedValue('ipc unavailable')
    await run.setup()
    expect(run.setupError.value).toBe('ipc unavailable')
  })

  it('a download during a run shows until the run starts', async () => {
    const run = await create()
    pendingRun()
    void run.start(URLS, testSettings(), null)
    emit({ type: 'browser-download', received: 1_000_000, total: null })
    frame()
    expect(run.download.value).toEqual({ received: 1_000_000, total: null })
    emit({ type: 'start', total: 4, out: '/pics/Shotix' })
    frame()
    expect(run.download.value).toBeNull()
    expect(run.builtinReady.value).toBe(true)
  })

  it('stops listening when its scope ends', async () => {
    const unlisten = vi.fn()
    vi.mocked(api.onEngineEvent).mockResolvedValue(unlisten)
    await create()
    scope!.stop()
    scope = undefined
    await flushPromises()
    expect(unlisten).toHaveBeenCalledTimes(1)
  })

  it('a run that fails before it starts names no folder', async () => {
    const run = await create()
    vi.mocked(api.runShoot).mockResolvedValue(summary({ out: '/pics/Shotix/Shop 1' }))
    await run.start(URLS, testSettings(), 'Shop')
    expect(run.out.value).toBe('/pics/Shotix/Shop 1')

    // The engine reports a job folder only once it exists: no `start` here.
    const pending = pendingRun()
    const started = run.start(URLS, testSettings(), 'Shop')
    emit({ type: 'fatal', message: 'cannot start browser: missing' })
    pending.fail('cannot start browser: missing')
    await started
    expect(run.out.value).toBeNull()
    expect(run.summary.value).toBeNull()
  })

  it('a run that fails after some shots keeps its rows', async () => {
    const run = await create()
    const pending = pendingRun()
    const started = run.start(URLS, testSettings(), null)
    emit({ type: 'ok', ...shot(1) })
    pending.fail('cannot start browser: crashed')
    await started
    expect(run.state.value).toBe('done')
    expect(run.rows.value).toHaveLength(1)
    expect(run.summary.value).toBeNull()
    expect(run.message.value).toEqual({
      key: 'runFailed',
      params: { error: 'cannot start browser: crashed' },
    })
  })

  it('a set-up after a run returns to the result', async () => {
    const run = await create()
    vi.mocked(api.runShoot).mockResolvedValue(summary())
    await run.start(URLS, testSettings(), null)
    vi.mocked(api.ensureBrowser).mockResolvedValue('/data/browser/chrome')
    await run.setup()
    expect(run.state.value).toBe('done')
    expect(run.summary.value).toEqual(summary())
  })
})
