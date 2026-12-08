<script setup lang="ts">
import { provideUiLabels } from '@noix-dev/brix-vue'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AdvancedSettings from './components/AdvancedSettings.vue'
import AppHeader from './components/AppHeader.vue'
import CollectionBar from './components/CollectionBar.vue'
import SizeChips from './components/SizeChips.vue'
import ThemeChoice from './components/ThemeChoice.vue'
import UrlField from './components/UrlField.vue'
import { brixCatalogue, brixLabels, detectLanguage, i18n, type Lang } from './i18n'
import * as api from './lib/api'
import { useLibrary } from './lib/useLibrary'

const { lib, outcome, movedTo, loadError, saveError, load } = useLibrary()
const { t } = useI18n()

// Language: the saved choice, else the system's; a change is stored.
const language = computed<Lang>({
  get: () => i18n.global.locale.value,
  set: (lang) => {
    i18n.global.locale.value = lang
    if (lib.value) lib.value.language = lang
  },
})
watch(
  () => i18n.global.locale.value,
  (lang) => (document.documentElement.lang = lang),
  { immediate: true },
)

/** The versions the update notice names; the update check fills them in. */
const updateVersions = ref({ v: '', current: '' })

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
    if (height > 0) api.fitWindow(height).catch(() => {})
  }, FIT_DELAY_MS)
}

onMounted(async () => {
  if (typeof ResizeObserver !== 'undefined' && main.value) {
    observer = new ResizeObserver(fit)
    observer.observe(main.value)
  }
  await load()
  i18n.global.locale.value = detectLanguage(navigator.language, lib.value?.language)
})

onBeforeUnmount(() => {
  observer?.disconnect()
  clearTimeout(fitTimer)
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
      <UrlField v-model="lib.working.urls" />
      <SizeChips />
      <ThemeChoice v-model="lib.working.settings.themes" />
      <AdvancedSettings />
    </template>
  </main>
</template>
