<script setup lang="ts">
import { Button, Keycap } from '@noix-dev/brix-vue'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '../lib/api'
import { pageName, type Run } from '../lib/run'
import type { ShotInfo } from '../lib/types'

/**
 * The run button (⌘↵ / Ctrl+↵), Cancel while running, then the progress,
 * the shot in progress or the result, "Open folder" and the result rows.
 */
const props = defineProps<{
  run: Run
  /** The run cannot start (set-up, loading or an invalid field). */
  disabled: boolean
}>()
const emit = defineEmits<{ start: [] }>()
const { t } = useI18n()
const { state, progress, current, rows, summary, out, message } = props.run

const isMac = /Mac|iPhone|iPad/.test(navigator.userAgent)
const shortcut = computed(() => (isMac ? ['⌘', '↵'] : [t('ctrlKey'), '↵']))

function onKey(e: KeyboardEvent) {
  if (e.key !== 'Enter' || e.repeat || !(isMac ? e.metaKey : e.ctrlKey)) return
  // Enter confirms a word being composed, and a dialog owns the keyboard.
  // (Danger confirmations are alert dialogs.)
  if (e.isComposing || document.querySelector('[role="dialog"], [role="alertdialog"]')) return
  e.preventDefault()
  if (!props.disabled && state.value !== 'running') emit('start')
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

const percent = computed(() => Math.round(progress.value * 100))

function label(shot: ShotInfo) {
  const page = pageName(shot.url) ?? t('home')
  return `${page} · ${shot.width} · ${shot.theme === 'dark' ? t('dark') : t('light')}`
}

/** A finished or failed run, kept in view until the next one starts. */
const hasResult = computed(() => summary.value !== null || rows.value.length > 0)
/**
 * The rows of a run that failed, without a result line of their own: the
 * failure, or why a later run did not start, takes the status line.
 */
const failedRun = computed(
  () =>
    state.value !== 'running' &&
    summary.value === null &&
    rows.value.length > 0 &&
    message.value !== null,
)

const result = computed(() => {
  const s = summary.value
  if (!s) return ''
  const done = t('done', { ok: s.done - s.failed, total: s.total }, s.total)
  return s.aborted ? `${t('cancelled')} · ${done}` : done
})

/** A failed cancel, reveal or open, shown until the next one. */
const actionError = ref<string | null>(null)
async function act(action: Promise<void>, failed: 'cancelFailed' | 'openFailed') {
  actionError.value = null
  try {
    await action
  } catch (e) {
    actionError.value = t(failed, { error: String(e) })
  }
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <Button
      v-if="state !== 'running'"
      data-testid="run"
      class="h-10 w-full text-sm font-semibold"
      :disabled="disabled"
      @click="emit('start')"
    >
      {{ t('go') }}
      <Keycap :keys="shortcut" class="ml-2" />
    </Button>
    <Button
      v-else
      data-testid="cancel"
      variant="outline"
      class="h-10 w-full text-sm"
      @click="act(run.cancel(), 'cancelFailed')"
    >
      {{ t('cancel') }}
    </Button>
    <p v-if="message && !failedRun" role="alert" class="text-xs text-destructive">
      {{ t(message.key, message.params ?? {}) }}
    </p>
  </div>

  <section v-if="state === 'running' || hasResult" class="flex flex-col gap-2.5">
    <div
      data-testid="run-progress"
      role="progressbar"
      aria-labelledby="run-status"
      aria-valuemin="0"
      aria-valuemax="100"
      :aria-valuenow="percent"
      class="h-1.5 overflow-hidden rounded-full bg-muted"
    >
      <i class="block h-full bg-primary transition-all" :style="{ width: `${percent}%` }" />
    </div>
    <div class="flex items-baseline justify-between gap-3 text-muted-foreground">
      <span id="run-status" data-testid="run-status" class="min-w-0">
        <template v-if="state === 'running'">
          <template v-if="current">
            <b class="font-medium text-foreground"
              >{{ current.done + 1 }} {{ t('of') }} {{ current.total }}</b
            >
            · {{ label(current) }}
          </template>
        </template>
        <span v-else-if="failedRun && message" role="alert" class="text-destructive">
          {{ t(message.key, message.params ?? {}) }}
        </span>
        <span v-else class="font-medium text-foreground">{{ result }}</span>
      </span>
      <button
        v-if="out"
        type="button"
        data-testid="open-folder"
        class="shrink-0 text-primary hover:underline"
        @click="act(api.openFolder(out), 'openFailed')"
      >
        {{ t('openFolder') }}
      </button>
    </div>
    <p v-if="actionError" role="alert" class="text-xs text-destructive">{{ actionError }}</p>
    <ul class="grid gap-1 text-xs">
      <template v-for="row in rows" :key="row.id">
        <li v-if="row.kind === 'ok'" data-testid="run-row" class="text-muted-foreground">
          <button
            type="button"
            class="flex gap-2 text-left hover:text-foreground"
            @click="act(api.reveal(row.shot.file), 'openFailed')"
          >
            <span class="text-success">✓</span> {{ label(row.shot) }}
          </button>
        </li>
        <li v-else-if="row.kind === 'warn'" data-testid="run-row" class="flex gap-2 text-warning">
          <span>!</span> {{ t('shotMessage', { shot: label(row.shot), message: row.message }) }}
        </li>
        <li v-else data-testid="run-row" class="flex gap-2 text-destructive">
          <span>✗</span> {{ t('shotMessage', { shot: label(row.shot), message: row.message }) }}
        </li>
      </template>
    </ul>
  </section>
</template>
