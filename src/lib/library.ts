// Pure operations on the in-memory library. They change `lib` in place, so
// they work on a plain object and on a reactive one alike. No Tauri here.

import type { Collection, Cookie, Library, Preset, Settings } from './types'

/** A deep copy of plain JSON data; safe for reactive proxies too. */
function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}

function newId(): string {
  return crypto.randomUUID()
}

/** Deep equality of plain JSON data, independent of key order. */
function jsonEqual(a: unknown, b: unknown): boolean {
  if (a === b) return true
  if (Array.isArray(a) || Array.isArray(b)) {
    return (
      Array.isArray(a) &&
      Array.isArray(b) &&
      a.length === b.length &&
      a.every((item, i) => jsonEqual(item, b[i]))
    )
  }
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false
  const ra = a as Record<string, unknown>
  const rb = b as Record<string, unknown>
  const keys = new Set([...Object.keys(ra), ...Object.keys(rb)])
  return [...keys].every((k) => jsonEqual(ra[k], rb[k]))
}

/** Sizes and themes are sets: their order changes nothing in the result. */
function settingsEqual(a: Settings, b: Settings): boolean {
  const canonical = (s: Settings) => ({
    ...s,
    sizes: [...s.sizes].sort(),
    themes: [...s.themes].sort(),
  })
  return jsonEqual(canonical(a), canonical(b))
}

/** The URLs in a text, split on whitespace. */
export function urlList(text: string): string[] {
  return text.split(/\s+/).filter(Boolean)
}

function sameUrls(a: string[], b: string[]): boolean {
  return jsonEqual(urlList(a.join('\n')), urlList(b.join('\n')))
}

function selectedCollection(lib: Library): Collection | undefined {
  const id = lib.working.collectionId
  return id === null ? undefined : lib.collections.find((c) => c.id === id)
}

/** The preset a collection without own settings uses (as the core resolves it). */
function linkedPreset(lib: Library, c: Collection): Preset | undefined {
  return lib.presets.find((p) => p.id === c.presetId) ?? lib.presets[0]
}

/**
 * Mirrors `Library::effective_settings`: the collection's own settings, else
 * its preset's, else the first preset's. The core never leaves a library
 * without presets; should it happen, the working settings stand in. The
 * result is the stored object: copy it before changing it.
 */
export function effectiveSettings(lib: Library, c: Collection): Settings {
  return c.settings ?? linkedPreset(lib, c)?.settings ?? lib.working.settings
}

/**
 * Whether the working state differs from what is selected: the collection's
 * URLs and effective settings, or, with no collection, the preset's settings.
 */
export function isModified(lib: Library): boolean {
  const c = selectedCollection(lib)
  if (c) {
    return (
      !sameUrls([lib.working.urls], c.urls) ||
      !settingsEqual(lib.working.settings, effectiveSettings(lib, c))
    )
  }
  return settingsDifferFromPreset(lib)
}

/** Whether the working settings differ from the selected preset's; false without one. */
export function settingsDifferFromPreset(lib: Library): boolean {
  const p = lib.presets.find((p) => p.id === lib.working.presetId)
  return p !== undefined && !settingsEqual(lib.working.settings, p.settings)
}

/**
 * Loads a collection into the working state. `null` only unlinks it: the
 * working URLs and settings stay.
 */
export function selectCollection(lib: Library, id: string | null): void {
  if (id === null) {
    lib.working.collectionId = null
    return
  }
  const c = lib.collections.find((c) => c.id === id)
  if (!c) return
  lib.working.collectionId = c.id
  lib.working.urls = c.urls.join('\n')
  lib.working.settings = clone(effectiveSettings(lib, c))
  lib.working.presetId = c.settings ? null : (linkedPreset(lib, c)?.id ?? null)
}

/** Replaces the working settings with a copy of the preset's. */
export function selectPreset(lib: Library, id: string): void {
  const p = lib.presets.find((p) => p.id === id)
  if (!p) return
  lib.working.presetId = p.id
  lib.working.settings = clone(p.settings)
}

/**
 * Saves the working URLs as the selected collection, or as a new one when
 * `asNew` or none is selected, and selects it. `withSettings` stores a copy of
 * the working settings; otherwise the collection links `presetId` and setting
 * changes stay unsaved. Throws, changing nothing, when that preset does not
 * exist. Returns the collection's id.
 */
export function saveCollection(
  lib: Library,
  opts: { name: string; asNew: boolean } & (
    { withSettings: true } | { withSettings: false; presetId: string }
  ),
): string {
  if (!opts.withSettings && !lib.presets.some((p) => p.id === opts.presetId)) {
    throw new Error(`no preset with the id ${opts.presetId}`)
  }
  const fields = {
    name: opts.name,
    urls: urlList(lib.working.urls),
    settings: opts.withSettings ? clone(lib.working.settings) : null,
    presetId: opts.withSettings ? null : opts.presetId,
  }
  let c = opts.asNew ? undefined : selectedCollection(lib)
  if (c) {
    Object.assign(c, fields)
  } else {
    c = { id: newId(), ...fields }
    lib.collections.push(c)
  }
  lib.working.collectionId = c.id
  return c.id
}

/**
 * Saves the working settings as the selected preset, or as a new one when
 * `asNew` or none is selected, and selects it. Returns the preset's id.
 */
export function savePreset(lib: Library, opts: { name: string; asNew: boolean }): string {
  const settings = clone(lib.working.settings)
  let p = opts.asNew ? undefined : lib.presets.find((p) => p.id === lib.working.presetId)
  if (p) {
    p.name = opts.name
    p.settings = settings
  } else {
    p = { id: newId(), name: opts.name, settings }
    lib.presets.push(p)
  }
  lib.working.presetId = p.id
  return p.id
}

export function renameCollection(lib: Library, id: string, name: string): void {
  const c = lib.collections.find((c) => c.id === id)
  if (c) c.name = name
}

/** Adds a copy of the collection named `name`; returns its id, or `null` when there is none. */
export function duplicateCollection(lib: Library, id: string, name: string): string | null {
  const c = lib.collections.find((c) => c.id === id)
  if (!c) return null
  const copy: Collection = { ...clone(c), id: newId(), name }
  lib.collections.push(copy)
  return copy.id
}

/** Removes a collection; when it was selected, the working state stays, unlinked. */
export function deleteCollection(lib: Library, id: string): void {
  lib.collections = lib.collections.filter((c) => c.id !== id)
  if (lib.working.collectionId === id) lib.working.collectionId = null
}

/**
 * Mirrors `Library::delete_preset`: collections linked to the preset get a
 * copy of its settings. Returns `false`, and changes nothing, for the last
 * preset.
 */
export function deletePreset(lib: Library, id: string): boolean {
  const pos = lib.presets.findIndex((p) => p.id === id)
  if (pos < 0) return true
  if (lib.presets.length <= 1) return false
  const [removed] = lib.presets.splice(pos, 1)
  for (const c of lib.collections) {
    if (c.presetId !== id) continue
    if (c.settings === null) c.settings = clone(removed.settings)
    c.presetId = null
  }
  if (lib.working.presetId === id) lib.working.presetId = null
  return true
}

/** A `u32` as Rust's `str::parse` reads it. */
function parseU32(s: string): number | null {
  const t = s.trim()
  if (!/^\+?\d+$/.test(t)) return null
  const n = Number(t)
  return n <= 0xffff_ffff ? n : null
}

/** Mirrors the core's `parse_size`: `WIDTHxHEIGHT` (x, X, × or *), both above 0. */
export function parseSize(raw: string): { width: number; height: number } | null {
  const sep = /[xX×*]/.exec(raw)
  if (!sep) return null
  const width = parseU32(raw.slice(0, sep.index))
  const height = parseU32(raw.slice(sep.index + 1))
  if (!width || !height) return null
  return { width, height }
}

/**
 * Adds a size chip (as `WxH`) and selects it in the working settings.
 * Returns `false` when `raw` is no valid size.
 */
export function addSizeChip(lib: Library, raw: string): boolean {
  const v = parseSize(raw)
  if (!v) return false
  const size = `${v.width}x${v.height}`
  if (!lib.sizeChips.includes(size)) lib.sizeChips.push(size)
  if (!lib.working.settings.sizes.includes(size)) lib.working.settings.sizes.push(size)
  return true
}

/** Removes a size chip, and the size from the working settings. */
export function removeSizeChip(lib: Library, size: string): void {
  lib.sizeChips = lib.sizeChips.filter((s) => s !== size)
  lib.working.settings.sizes = lib.working.settings.sizes.filter((s) => s !== size)
}

/**
 * The sizes to show as chips: the chip list, then any selected size missing
 * from it (from a preset, a collection or an import), so every size a run
 * uses can be seen and turned off.
 */
export function shownSizes(lib: Library): string[] {
  const extra = lib.working.settings.sizes.filter((s) => !lib.sizeChips.includes(s))
  return [...lib.sizeChips, ...new Set(extra)]
}

/**
 * Mirrors the core's `parse_cookie_list`: `name=value` pairs separated by `;`
 * or line breaks, empty parts skipped, both sides trimmed, the name not
 * empty. On failure, `invalid` is the first part that is no cookie.
 */
export function parseCookieList(
  text: string,
): { ok: true; cookies: Cookie[] } | { ok: false; invalid: string } {
  const cookies: Cookie[] = []
  for (const part of text.split(/[;\n\r]/)) {
    const raw = part.trim()
    if (!raw) continue
    const eq = raw.indexOf('=')
    const name = eq < 0 ? '' : raw.slice(0, eq).trim()
    if (!name) return { ok: false, invalid: raw }
    cookies.push({ name, value: raw.slice(eq + 1).trim() })
  }
  return { ok: true, cookies }
}

/** Cookies as the cookie field shows them; `parseCookieList` reads it back. */
export function formatCookies(cookies: Cookie[]): string {
  return cookies.map((c) => `${c.name}=${c.value}`).join('; ')
}

/** The hide field's selectors: split on commas and line breaks. */
export function splitHide(text: string): string[] {
  return text
    .split(/[,\n\r]/)
    .map((s) => s.trim())
    .filter(Boolean)
}

/** The path rules of the system the app runs on. */
export type PathStyle = 'unix' | 'windows'

const FULL_PATH: Record<PathStyle, RegExp> = {
  // The home folder (`~`, `~/…`) or a path from the root (`/…`).
  unix: /^(~(?:\/|$)|\/)/,
  // The home folder (`~`, `~\…`, `~/…`), a drive (`C:\…`, `C:/…`) or a
  // network share (`\\server\…`).
  windows: /^(~(?:[/\\]|$)|[A-Za-z]:[/\\]|\\\\)/,
}

/**
 * Whether an output folder is one a run accepts on a system with `style`
 * paths, as the backend decides it: the home folder or a full path. Until the
 * system is known (`null`), what either accepts. The backend checks it again.
 */
export function isFullPath(path: string, style: PathStyle | null): boolean {
  if (style === null) return FULL_PATH.unix.test(path) || FULL_PATH.windows.test(path)
  return FULL_PATH[style].test(path)
}
