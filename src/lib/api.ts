// Typed wrappers for the Tauri commands in src-tauri/src/commands.rs, and for
// the few Tauri APIs the app uses directly. Every command rejects with a
// message for the user; `ensureBrowser` with a `SetupError` that carries one.

import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { openUrl as openExternal } from '@tauri-apps/plugin-opener'
import type { MenuLabels } from '../i18n'
import type {
  EngineEvent,
  ExchangeFile,
  ExportKind,
  ImportChoice,
  ImportResult,
  Library,
  LoadResult,
  Release,
  Settings,
  Summary,
} from './types'

/** The Tauri event that carries every engine event. */
export const ENGINE_EVENT = 'shotix://event'

export function loadLibrary(): Promise<LoadResult> {
  return invoke('load_library')
}

/**
 * Hands the library to the session and writes it. Resolves to whether it was
 * written: `false` when the session loaded it read-only (no error).
 */
export function saveLibrary(library: Library): Promise<boolean> {
  return invoke('save_library', { library })
}

/**
 * Provides the browser for runs (downloading it first if needed); resolves
 * to its path. Rejects with a `SetupError`, unlike the other commands.
 */
export function ensureBrowser(): Promise<string> {
  return invoke('ensure_browser')
}

/** Resolves to the browser's version string. */
export function probeBrowser(path: string): Promise<string> {
  return invoke('probe_browser', { path })
}

/** Browsers found in the platform's standard install locations. */
export function detectBrowsers(): Promise<string[]> {
  return invoke('detect_browsers')
}

/**
 * Captures `urls` with `settings`; `name` (a collection's) leads the run
 * folder's name when `settings.subfolder` is on.
 * Progress arrives through `onEngineEvent`.
 */
export function runShoot(
  urls: string[],
  settings: Settings,
  name: string | null,
): Promise<Summary> {
  return invoke('run_shoot', { urls, settings, name })
}

/** Keeps the main window above other windows, or not. */
export function setAlwaysOnTop(on: boolean): Promise<void> {
  return invoke('set_always_on_top', { on })
}

export function cancelShoot(): Promise<void> {
  return invoke('cancel_shoot')
}

/**
 * Fits the window height to `height` px of content (capped by the backend).
 * `viewport` is the visible height of the page now: the backend adds what
 * covers the rest of the window, such as the title bar on macOS.
 */
export function fitWindow(height: number, viewport: number): Promise<void> {
  return invoke('fit_window', { height, viewport })
}

/** Shows a file in the system file manager. */
export function reveal(path: string): Promise<void> {
  return invoke('reveal', { path })
}

export function openFolder(path: string): Promise<void> {
  return invoke('open_folder', { path })
}

/** `null` when the dialog was cancelled. */
export function pickFolder(): Promise<string | null> {
  return invoke('pick_folder')
}

/**
 * The entries of a picked `.txt` URL list, read as the CLI reads it (no
 * blank lines, no `#` comments); `null` when cancelled. `filterName` names
 * the file dialog's filter in the UI language.
 */
export function pickUrlList(filterName: string): Promise<string[] | null> {
  return invoke('pick_url_list', { filterName })
}

/** The picked browser executable; `null` when cancelled. */
export function pickBrowser(): Promise<string | null> {
  return invoke('pick_browser')
}

/**
 * Asks where to save the collection or preset `id` of `library` as an
 * exchange file; `false` when cancelled. The backend builds the file, so the
 * machine-specific output folder never leaves the machine.
 */
export function exportExchange(library: Library, kind: ExportKind, id: string): Promise<boolean> {
  return invoke('export_exchange', { library, kind, id })
}

/** Asks for an exchange file and reports its conflict; `null` when cancelled. */
export function importExchange(): Promise<ImportResult | null> {
  return invoke('import_exchange')
}

/**
 * Resolves to `library` with `file` imported as `choice` says. `link` links
 * a collection whose name and preset name both exist to that preset.
 */
export function applyImport(
  library: Library,
  file: ExchangeFile,
  choice: ImportChoice,
  link = false,
): Promise<Library> {
  return invoke('apply_import', { library, file, choice, link })
}

/** The latest release when the user should hear about it, otherwise `null`. */
export function checkUpdate(): Promise<Release | null> {
  return invoke('check_update')
}

export function onEngineEvent(cb: (event: EngineEvent) => void): Promise<UnlistenFn> {
  return listen<EngineEvent>(ENGINE_EVENT, (e) => cb(e.payload))
}

/**
 * Rebuilds the app menu with its labels in the UI language (macOS; elsewhere
 * a no-op).
 */
export function setMenuLabels(labels: MenuLabels): Promise<void> {
  return invoke('set_menu_labels', { labels })
}

/** The system the backend runs on: `windows`, `macos`, `linux` or another. */
export function platform(): Promise<string> {
  return invoke('platform')
}

/** The app's own version. */
export function appVersion(): Promise<string> {
  return getVersion()
}

/** Opens a web page in the default browser. */
export function openUrl(url: string): Promise<void> {
  return openExternal(url)
}

/**
 * Runs `cb` when the user closes the window; the window closes once it
 * settles. The backend then cancels runs and waits for work in progress.
 */
export function onCloseRequested(cb: () => Promise<void>): Promise<UnlistenFn> {
  return getCurrentWindow().onCloseRequested(() => cb())
}
