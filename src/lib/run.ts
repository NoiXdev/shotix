// A screenshot run as the main window shows it: checks the input, starts the
// run, turns engine events into progress and result rows, and provides the
// built-in browser on first launch. Event bursts are applied once per
// animation frame; long runs keep only the latest successful rows.

import { onScopeDispose, ref, shallowRef } from 'vue'
import type { MessageKey } from '../i18n'
import * as api from './api'
import type { EngineEvent, SetupError, Settings, ShotInfo, Summary } from './types'

/** The most successful rows a run keeps; failures and warnings are all kept. */
export const MAX_OK_ROWS = 200

export type RunState = 'idle' | 'setup' | 'setup-error' | 'running' | 'done'

/** One line of the result list: a finished shot (`ok`, `error`) or a warning. */
export interface Row {
  /** Increases in the order the rows happened. */
  id: number
  kind: 'ok' | 'warn' | 'error'
  shot: ShotInfo
  message?: string
}

/** Why a run did not start or failed, as a catalogue key and its values. */
export interface RunMessage {
  key: MessageKey
  params?: Record<string, string>
}

/** Download progress of the built-in browser, in bytes. */
export interface Download {
  received: number
  total: number | null
}

/** Mirrors the core's URL parsing: `http(s)://` is optional, `https://` is assumed. */
function isValidUrl(input: string): boolean {
  const full = /^https?:\/\//i.test(input) ? input : `https://${input}`
  try {
    new URL(full)
    return true
  } catch {
    return false
  }
}

/** What stops a run from starting, checked in the order the user reads the window. */
export function validateRun(urls: string[], settings: Settings): RunMessage | null {
  if (urls.length === 0) return { key: 'noUrl' }
  const invalid = urls.find((u) => !isValidUrl(u))
  if (invalid !== undefined) return { key: 'invalidUrl', params: { url: invalid } }
  if (settings.sizes.length === 0) return { key: 'noSize' }
  if (settings.themes.length === 0) return { key: 'noTheme' }
  return null
}

/**
 * The page part of a shot's name, as the core's `slug` makes it for the file
 * name; `null` for the home page.
 */
export function pageName(url: string): string | null {
  let path: string
  try {
    path = new URL(url).pathname.toLowerCase()
  } catch {
    return url
  }
  const slug = path
    .split(/[^a-z0-9]+/)
    .filter(Boolean)
    .join('-')
  return slug || null
}

/** The shot of a `shot`, `ok`, `warn` or `error` event, without the event's own fields. */
function shotOf(e: ShotInfo): ShotInfo {
  const { url, width, height, theme, file, done, total } = e
  return { url, width, height, theme, file, done, total }
}

/** Whether an `ensure_browser` rejection is a `SetupError`. */
function isSetupError(error: unknown): error is SetupError {
  return typeof error === 'object' && error !== null && 'code' in error && 'message' in error
}

/**
 * A run and the browser set-up, listening to engine events until the
 * calling scope (a component) ends.
 */
export function useRun() {
  const state = ref<RunState>('idle')
  /** Finished shots of all shots, 0 to 1. */
  const progress = ref(0)
  /** The shot being taken. */
  const current = shallowRef<ShotInfo | null>(null)
  const rows = shallowRef<Row[]>([])
  const summary = shallowRef<Summary | null>(null)
  /** The output folder of the run (absolute), once it started. */
  const out = ref<string | null>(null)
  const message = shallowRef<RunMessage | null>(null)
  /** Browser download progress, while one is under way. */
  const download = shallowRef<Download | null>(null)
  const setupError = ref<string | null>(null)
  /** Whether the built-in browser is known to be there. */
  const builtinReady = ref(false)

  // Engine events land here and reach the refs once per frame.
  let okRows: Row[] = []
  let problemRows: Row[] = []
  let nextId = 0
  let latest: {
    progress: number
    current: ShotInfo | null
    download: Download | null
    out: string | null
  } = { progress: 0, current: null, download: null, out: null }
  let frame: number | null = null

  function apply() {
    if (frame !== null) cancelAnimationFrame(frame)
    frame = null
    progress.value = latest.progress
    current.value = latest.current
    download.value = latest.download
    out.value = latest.out
    rows.value = mergeRows(okRows.slice(-MAX_OK_ROWS), problemRows)
  }

  function schedule() {
    frame ??= requestAnimationFrame(apply)
  }

  function reset() {
    okRows = []
    problemRows = []
    latest = { progress: 0, current: null, download: null, out: null }
    summary.value = null
    apply()
  }

  function addRow(kind: Row['kind'], shot: ShotInfo, message?: string) {
    const row: Row = { id: nextId++, kind, shot, message }
    if (kind !== 'ok') {
      problemRows.push(row)
      return
    }
    okRows.push(row)
    // Trimmed in batches, so a long run does not copy the list on every shot.
    if (okRows.length >= 2 * MAX_OK_ROWS) okRows = okRows.slice(-MAX_OK_ROWS)
  }

  function finish(result: Summary) {
    latest.current = null
    latest.download = null
    latest.progress = result.total > 0 ? result.done / result.total : 1
    latest.out = result.out
    apply()
    summary.value = result
    state.value = 'done'
  }

  function onEvent(event: EngineEvent) {
    if (event.type === 'browser-download') {
      if (state.value !== 'setup' && state.value !== 'running') return
      latest.download = { received: event.received, total: event.total }
      schedule()
      return
    }
    if (state.value !== 'running') return
    switch (event.type) {
      case 'start':
        // A browser downloaded for this run is there now.
        if (latest.download !== null) builtinReady.value = true
        latest.download = null
        latest.out = event.out
        break
      case 'shot':
        latest.current = shotOf(event)
        break
      case 'warn':
        addRow('warn', shotOf(event), event.message)
        break
      case 'ok':
      case 'error':
        addRow(event.type, shotOf(event), event.type === 'error' ? event.message : undefined)
        latest.progress = event.total > 0 ? event.done / event.total : 1
        break
      case 'end':
        finish({
          total: event.total,
          done: event.done,
          failed: event.failed,
          out: event.out,
          aborted: event.aborted,
        })
        return
      case 'fatal':
        // `run_shoot` rejects with the same message.
        return
    }
    schedule()
  }

  /** Checks the input, then runs; resolves when the run has ended. */
  async function start(urls: string[], settings: Settings, name: string | null): Promise<void> {
    if (state.value === 'running' || state.value === 'setup') return
    message.value = validateRun(urls, settings)
    if (message.value) return
    reset()
    state.value = 'running'
    try {
      const result = await api.runShoot(urls, settings, name)
      if (state.value === 'running') finish(result)
    } catch (e) {
      const error = String(e)
      apply()
      state.value = rows.value.length > 0 ? 'done' : 'idle'
      message.value = error === 'busy' ? { key: 'busy' } : { key: 'runFailed', params: { error } }
    }
  }

  /** Stops the run at once; it ends as an aborted summary. Rejects when the backend cannot. */
  async function cancel(): Promise<void> {
    await api.cancelShoot()
  }

  /** Provides the built-in browser, downloading it if needed. */
  async function setup(): Promise<void> {
    if (state.value === 'running' || state.value === 'setup') return
    // A finished run stays in view while the browser is set up, and after.
    const settled = () => (summary.value !== null || rows.value.length > 0 ? 'done' : 'idle')
    state.value = 'setup'
    setupError.value = null
    latest.download = null
    apply()
    try {
      await api.ensureBrowser()
      builtinReady.value = true
      state.value = settled()
    } catch (e) {
      // Cancelled only when the app closes: nothing to retry.
      if (isSetupError(e) && e.code === 'cancelled') {
        state.value = settled()
      } else {
        state.value = 'setup-error'
        setupError.value = isSetupError(e) ? e.message : String(e)
      }
    } finally {
      latest.download = null
      apply()
    }
  }

  const listening = api.onEngineEvent(onEvent)
  onScopeDispose(() => {
    if (frame !== null) cancelAnimationFrame(frame)
    void listening.then((unlisten) => unlisten())
  })

  return {
    state,
    progress,
    current,
    rows,
    summary,
    out,
    message,
    download,
    setupError,
    builtinReady,
    start,
    cancel,
    setup,
  }
}

export type Run = ReturnType<typeof useRun>

/** Both lists in the order the rows happened. */
function mergeRows(a: Row[], b: Row[]): Row[] {
  const merged: Row[] = []
  let i = 0
  let j = 0
  while (i < a.length || j < b.length) {
    if (j >= b.length || (i < a.length && a[i].id < b[j].id)) merged.push(a[i++])
    else merged.push(b[j++])
  }
  return merged
}
