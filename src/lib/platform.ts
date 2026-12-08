// The system the app runs on, as far as the front end needs it.

import { ref } from 'vue'
import * as api from './api'
import type { PathStyle } from './library'

/** The path rules of the system the app runs on; `null` until the backend has named it. */
export const pathStyle = ref<PathStyle | null>(null)

/** Asks the backend for its system once; a failure leaves the style unknown. */
export async function loadPathStyle(): Promise<void> {
  try {
    pathStyle.value = (await api.platform()) === 'windows' ? 'windows' : 'unix'
  } catch {
    // Both rule sets keep applying; the backend checks every run anyway.
  }
}
