<script setup lang="ts">
import { UpdateNotice, provideUiLabels } from '@noix-dev/brix-vue'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AdvancedSettings from './components/AdvancedSettings.vue'
import AppHeader from './components/AppHeader.vue'
import BrowserSetupBox from './components/BrowserSetupBox.vue'
import CollectionBar from './components/CollectionBar.vue'
import RunPanel from './components/RunPanel.vue'
import SizeChips from './components/SizeChips.vue'
import ThemeChoice from './components/ThemeChoice.vue'
import UrlField from './components/UrlField.vue'
import { brixCatalogue, brixLabels, detectLanguage, i18n, menuLabels, type Lang } from './i18n'
import * as api from './lib/api'
import { urlList } from './lib/library'
import { loadPathStyle } from './lib/platform'
import { useRun } from './lib/run'
import type { Release } from './lib/types'
import { useLibrary } from './lib/useLibrary'

const { lib, outcome, movedTo, loadError, saveError, load, flush } = useLibrary()
const { t } = useI18n()
const run = useRun()
const { state: runState, download, setupError, builtinReady } = run

// Language: the saved choice, else the system's; a change is stored. The
// system's is used at once, so the window does not show English while the
// library loads; the saved choice replaces it once loaded.
i18n.global.locale.value = detectLanguage(navigator.language)
const language = computed<Lang>({
  get: () => i18n.global.locale.value,
  set: (lang) => {
    i18n.global.locale.value = lang
    if (lib.value) lib.value.language = lang
  },
})
watch(
  () => i18n.global.locale.value,
  (lang) => {
    document.documentElement.lang = lang
    // The menu has no catalogue of its own; a failure leaves the old labels.
    api.setMenuLabels(menuLabels(lang)).catch(() => {})
  },
  { immediate: true },
)

/** The versions the update notice names; the update check fills them in. */
const updateVersions = ref({ v: '', current: '' })

// Update check: on start and every 24 hours while open. The backend answers
// only with a release the user should hear about; failures are silent.
const UPDATE_INTERVAL_MS = 24 * 60 * 60 * 1000
const release = shallowRef<Release | null>(null)
let updateTimer: ReturnType<typeof setInterval> | undefined

async function checkUpdate() {
  try {
    const latest = await api.checkUpdate()
    if (latest) updateVersions.value = { v: latest.version, current: await api.appVersion() }
    release.value = latest
  } catch {
    // Nothing the user can act on.
  }
}

const updateAvailable = computed(
  () =>
    release.value !== null &&
    lib.value !== null &&
    lib.value.updateCheck &&
    lib.value.dismissedUpdate !== release.value.version,
)

function openRelease() {
  if (release.value) api.openUrl(release.value.url).catch(() => {})
}

/** Dismissed per version: the notice returns for the next one. */
function dismissUpdate() {
  if (lib.value && release.value) lib.value.dismissedUpdate = release.value.version
}

// Running
/** Whether the wait or cookie field holds text that does not parse. */
const settingsInvalid = ref(false)
const browserReady = computed(() => lib.value?.browser.mode === 'custom' || builtinReady.value)
const runDisabled = computed(
  () =>
    lib.value === null ||
    settingsInvalid.value ||
    !browserReady.value ||
    runState.value === 'setup',
)

function startRun() {
  if (runDisabled.value || !lib.value) return
  const { working, collections } = lib.value
  const name = collections.find((c) => c.id === working.collectionId)?.name ?? null
  void run.start(urlList(working.urls), working.settings, name)
}

/** The browser set-up box: on first launch, after a failure, or downloading for a run. */
const showSetup = computed(
  () =>
    runState.value === 'setup' ||
    (runState.value === 'setup-error' && lib.value?.browser.mode === 'builtin') ||
    (runState.value === 'running' && download.value !== null),
)

// The built-in browser is provided as soon as it is the one runs use: once
// the library has loaded, when the user switches back to it, and after a run
// during which they did. A failed set-up waits for "Try again".
watch(
  () => [lib.value?.browser.mode, runState.value === 'running'] as const,
  ([mode, running]) => {
    const settled = runState.value === 'idle' || runState.value === 'done'
    if (mode === 'builtin' && !running && settled && !builtinReady.value) void run.setup()
  },
)

provideUiLabels(() => ({
  ...brixCatalogue(language.value),
  ...brixLabels(i18n.global.t, updateVersions.value),
}))

/** What the user must know about the loaded library, if anything. */
const notice = computed(() => {
  switch (outcome.value) {
    case 'too-new':
      return t('readOnlyNotice')
    case 'recovery-failed':
      return t('recoveryFailedNotice', { error: loadError.value ?? '' })
    case 'recovered':
      return t('recoveredNotice', { path: movedTo.value ?? '' })
    default:
      return null
  }
})

// The window height follows the content, debounced like a burst of layout changes.
const FIT_DELAY_MS = 50
const main = ref<HTMLElement | null>(null)
let observer: ResizeObserver | undefined
let fitTimer: ReturnType<typeof setTimeout> | undefined

function fit() {
  clearTimeout(fitTimer)
  fitTimer = setTimeout(() => {
    const height = main.value?.offsetHeight ?? 0
    // Failing to resize changes nothing the user can act on.
    if (height > 0) api.fitWindow(height, window.innerHeight).catch(() => {})
  }, FIT_DELAY_MS)
}

// Edits of the last moments are saved before the window closes; the backend
// then cancels runs and waits for the save. Capped, so closing never hangs.
const CLOSE_SAVE_LIMIT_MS = 3000
const stopCloseHandler = api.onCloseRequested(() =>
  Promise.race([flush(), new Promise<void>((r) => setTimeout(r, CLOSE_SAVE_LIMIT_MS))]),
)

// The window stays on top as the library says: once loaded, and on a change.
watch(
  () => lib.value?.alwaysOnTop,
  (on) => {
    if (on !== undefined) api.setAlwaysOnTop(on).catch(() => {})
  },
  { immediate: true },
)

let unmounted = false

onMounted(async () => {
  void loadPathStyle()
  if (typeof ResizeObserver !== 'undefined' && main.value) {
    observer = new ResizeObserver(fit)
    observer.observe(main.value)
  }
  await load()
  i18n.global.locale.value = detectLanguage(navigator.language, lib.value?.language)
  // Gone while loading: nothing left to check updates for.
  if (unmounted) return
  void checkUpdate()
  updateTimer = setInterval(() => void checkUpdate(), UPDATE_INTERVAL_MS)
})

onBeforeUnmount(() => {
  unmounted = true
  observer?.disconnect()
  clearTimeout(fitTimer)
  clearInterval(updateTimer)
  void stopCloseHandler.then((stop) => stop())
})
</script>

<template>
  <main
    ref="main"
    class="mx-auto flex w-full max-w-[460px] min-w-0 flex-col gap-5 overflow-x-hidden p-5 text-sm text-foreground"
  >
    <AppHeader v-model="language" />
    <template v-if="lib">
      <p
        v-if="notice"
        data-testid="library-notice"
        role="status"
        class="rounded-lg border border-border bg-muted p-3 text-xs"
      >
        {{ notice }}
      </p>
      <p
        v-if="saveError"
        data-testid="save-error"
        role="alert"
        class="rounded-lg border border-destructive bg-destructive/10 p-3 text-xs text-destructive"
      >
        {{ t('saveFailed', { error: saveError }) }}
      </p>
      <CollectionBar />
      <BrowserSetupBox
        v-if="showSetup"
        :download="download"
        :error="runState === 'setup-error' ? setupError : null"
        @retry="run.setup()"
      />
      <UrlField v-model="lib.working.urls" :disabled="runState === 'running'" />
      <SizeChips />
      <ThemeChoice v-model="lib.working.settings.themes" />
      <AdvancedSettings v-model:invalid="settingsInvalid" />
    </template>
    <RunPanel :run="run" :disabled="runDisabled" @start="startRun" />
  </main>
  <UpdateNotice :available="updateAvailable" @reload="openRelease" @dismiss="dismissUpdate" />
</template>
