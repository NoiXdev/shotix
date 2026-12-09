// TypeScript mirrors of the JSON shapes of `shotix-core` and the Tauri
// commands in src-tauri/src/commands.rs. Field names and casing follow the
// serde attributes there; keep both sides in step.

/** `settings::Theme` (lowercase). */
export type Theme = 'light' | 'dark'

/** `settings::Cookie`. */
export interface Cookie {
  name: string
  value: string
}

/** `settings::Settings` (camelCase); `out` is a path. */
export interface Settings {
  sizes: string[]
  themes: Theme[]
  dpr: number
  mobile: boolean
  hide: string[]
  cookies: Cookie[]
  storageThemeKey: string | null
  /** Milliseconds. */
  wait: number
  /** Milliseconds. */
  timeout: number
  out: string
  /** Whether a run saves into a folder of its own inside `out`. */
  subfolder: boolean
}

/** `library::Preset`. */
export interface Preset {
  id: string
  name: string
  settings: Settings
}

/**
 * `library::Collection`: either its own `settings`, or `null` and a link to
 * `presetId`.
 */
export interface Collection {
  id: string
  name: string
  urls: string[]
  settings: Settings | null
  presetId: string | null
}

/** `library::Working`: what the main window edits. */
export interface Working {
  collectionId: string | null
  presetId: string | null
  /** The URL text as typed, one or more URLs separated by whitespace. */
  urls: string
  settings: Settings
}

/** `library::BrowserChoice` (tagged on `mode`). */
export type BrowserChoice = { mode: 'builtin' } | { mode: 'custom'; path: string }

/** `library::Library`. */
export interface Library {
  schema: number
  presets: Preset[]
  collections: Collection[]
  sizeChips: string[]
  working: Working
  language: string | null
  updateCheck: boolean
  alwaysOnTop: boolean
  dismissedUpdate: string | null
  browser: BrowserChoice
}

/** `commands::LoadResult.outcome`. */
export type LoadOutcome = 'fresh' | 'loaded' | 'recovered' | 'too-new' | 'recovery-failed'

/** `commands::LoadResult`. */
export interface LoadResult {
  library: Library
  outcome: LoadOutcome
  /** Where an invalid library was moved ("recovered"). */
  movedTo?: string
  /** Why the library could not be read or moved aside ("recovery-failed"). */
  error?: string
}

/** `events::ShotInfo`. */
export interface ShotInfo {
  url: string
  width: number
  height: number
  theme: Theme
  file: string
  done: number
  total: number
}

/** `events::Summary`. */
export interface Summary {
  total: number
  done: number
  failed: number
  out: string
  aborted: boolean
}

/** `events::Event` (tagged on `type`, kebab-case), the `shotix://event` payload. */
export type EngineEvent =
  | { type: 'start'; total: number; out: string }
  | { type: 'browser-download'; received: number; total: number | null }
  | ({ type: 'shot' } & ShotInfo)
  | ({ type: 'ok' } & ShotInfo)
  | ({ type: 'warn'; message: string } & ShotInfo)
  | ({ type: 'error'; message: string } & ShotInfo)
  | { type: 'fatal'; message: string }
  | ({ type: 'end' } & Summary)

/** `commands::SetupError`: why `ensure_browser` failed. */
export interface SetupError {
  /** `cancelled` when the app is closing, `failed` otherwise. */
  code: 'cancelled' | 'failed'
  /** For the user. */
  message: string
}

/** `update::Release`. */
export interface Release {
  /** Without a leading `v`. */
  version: string
  url: string
}

/** Settings in an exchange file: exports never carry `out`. */
export type ExchangeSettings = Omit<Settings, 'out'> & { out?: string }

/** `exchange::ExchangeFile` (the body is flattened and tagged on `kind`). */
export type ExchangeFile = { schema: number } & (
  | {
      kind: 'collection'
      name: string
      urls: string[]
      settings: ExchangeSettings
      presetName: string | null
    }
  | { kind: 'preset'; name: string; settings: ExchangeSettings }
)

/** `commands::ExportKind` (lowercase): what an export writes. */
export type ExportKind = 'collection' | 'preset'

/** `exchange::Conflict` (tagged on `kind`, kebab-case). */
export type Conflict =
  | { kind: 'none' }
  | { kind: 'preset-name-exists'; presetId: string }
  /** `presetId`: the preset the file names exists too; the import may link it. */
  | { kind: 'collection-name-exists'; collectionId: string; presetId: string | null }
  | { kind: 'preset-file-name-exists'; presetId: string }

/** `exchange::ImportChoice` (kebab-case). */
export type ImportChoice = 'link-to-existing-preset' | 'keep-own-settings' | 'replace' | 'keep-both'

/** `commands::ImportResult`. */
export interface ImportResult {
  file: ExchangeFile
  conflict: Conflict
}
