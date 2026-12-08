// The app's library state: loaded once and handed to the backend debounced
// after every change. The backend writes it to disk unless it loaded it
// read-only; either way the session uses it (browser setting, imports, update
// check).

import { computed, effectScope, ref, watch } from 'vue'
import * as api from './api'
import type { Library, LoadOutcome } from './types'

/** How long after the last change the library is saved. */
export const SAVE_DELAY_MS = 400

/** A fresh, independent library state. The app uses the shared one (`useLibrary`). */
export function createLibrary() {
  const lib = ref<Library | null>(null)
  const outcome = ref<LoadOutcome | null>(null)
  /** Where an invalid library was moved ("recovered"). */
  const movedTo = ref<string | null>(null)
  /** Why the library could not be read ("recovery-failed"). */
  const loadError = ref<string | null>(null)
  /** The last save's error; `null` after a successful save. A read-only session is no error. */
  const saveError = ref<string | null>(null)
  /** A library written by a newer version, or one that could not be read, is never written. */
  const readOnly = computed(
    () => outcome.value === 'too-new' || outcome.value === 'recovery-failed',
  )

  let timer: ReturnType<typeof setTimeout> | undefined
  /**
   * Settles once every save started so far has. Saves are chained on it, so
   * one never overtakes another on its way to the backend.
   */
  let saving: Promise<void> = Promise.resolve()

  async function load(): Promise<void> {
    const result = await api.loadLibrary()
    outcome.value = result.outcome
    movedTo.value = result.movedTo ?? null
    loadError.value = result.error ?? null
    lib.value = result.library
  }

  async function save(library: Library): Promise<void> {
    try {
      await api.saveLibrary(library)
      saveError.value = null
    } catch (e) {
      saveError.value = String(e)
    }
  }

  /**
   * Saves now when a save is pending, and settles once every save has
   * reached the backend: closing the window waits for it.
   */
  async function flush(): Promise<void> {
    if (timer !== undefined) {
      clearTimeout(timer)
      timer = undefined
      const library = lib.value
      // `save` never rejects, so the chain never breaks.
      if (library !== null) saving = saving.then(() => save(library))
    }
    await saving
  }

  watch(
    lib,
    (_, old) => {
      // The first load is no change.
      if (old === null) return
      clearTimeout(timer)
      timer = setTimeout(() => void flush(), SAVE_DELAY_MS)
    },
    { deep: true },
  )

  return { lib, outcome, movedTo, loadError, saveError, readOnly, load, flush }
}

export type LibraryState = ReturnType<typeof createLibrary>

let shared: LibraryState | undefined

/** The app-wide library state; it outlives the component that first asks for it. */
export function useLibrary(): LibraryState {
  shared ??= effectScope(true).run(createLibrary)!
  return shared
}
