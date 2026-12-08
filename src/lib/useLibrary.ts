// The app's library state: loaded once, saved debounced after every change,
// never saved when the backend loaded it read-only.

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
  /** The last save's error; `null` after a successful save. */
  const saveError = ref<string | null>(null)
  /** A library written by a newer version, or one that could not be read, is never saved. */
  const readOnly = computed(
    () => outcome.value === 'too-new' || outcome.value === 'recovery-failed',
  )

  let timer: ReturnType<typeof setTimeout> | undefined

  async function load(): Promise<void> {
    const result = await api.loadLibrary()
    outcome.value = result.outcome
    movedTo.value = result.movedTo ?? null
    loadError.value = result.error ?? null
    lib.value = result.library
  }

  /** Saves now when a save is pending. */
  async function flush(): Promise<void> {
    if (timer === undefined) return
    clearTimeout(timer)
    timer = undefined
    if (lib.value === null || readOnly.value) return
    try {
      await api.saveLibrary(lib.value)
      saveError.value = null
    } catch (e) {
      saveError.value = String(e)
    }
  }

  watch(
    lib,
    (_, old) => {
      // The first load is no change; a read-only library is never saved.
      if (old === null || readOnly.value) return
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
