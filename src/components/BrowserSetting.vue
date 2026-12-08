<script setup lang="ts">
import { Button, Input, SegmentedChoice } from '@noix-dev/brix-vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '../lib/api'
import type { BrowserChoice } from '../lib/types'

/**
 * The browser for runs: the built-in one, or an own browser by path. An own
 * browser that cannot be started makes the backend fall back to the built-in
 * one, so this says so plainly under the field.
 */
const choice = defineModel<BrowserChoice>({ required: true })
/** Whether the own browser cannot be started (runs then fall back to the built-in one). */
const invalid = defineModel<boolean>('invalid', { default: false })
const { t } = useI18n()

const path = computed(() => (choice.value.mode === 'custom' ? choice.value.path : null))
/** The path as typed; it becomes the choice on change (Enter or leaving the field). */
const draft = ref(path.value ?? '')
/** The last own path, restored when switching back from the built-in browser. */
let lastPath = path.value ?? ''

type Status = { kind: 'idle' } | { kind: 'found'; version: string } | { kind: 'invalid' }
const status = ref<Status>({ kind: 'idle' })
let probeId = 0

async function probe(p: string) {
  const id = ++probeId
  if (!p.trim()) {
    status.value = { kind: 'invalid' }
    return
  }
  status.value = { kind: 'idle' }
  try {
    const version = await api.probeBrowser(p)
    if (id === probeId) status.value = { kind: 'found', version }
  } catch {
    if (id === probeId) status.value = { kind: 'invalid' }
  }
}

watch(
  () => path.value !== null && status.value.kind === 'invalid',
  (v) => (invalid.value = v),
  { immediate: true },
)

watch(
  path,
  (p) => {
    if (p === null) {
      probeId++
      status.value = { kind: 'idle' }
      return
    }
    draft.value = p
    lastPath = p
    void probe(p)
  },
  { immediate: true },
)

async function chooseMode(mode: string) {
  if (mode === 'builtin') {
    choice.value = { mode: 'builtin' }
    return
  }
  if (path.value !== null) return
  let prefill = lastPath
  if (!prefill) {
    try {
      prefill = (await api.detectBrowsers())[0] ?? ''
    } catch {
      prefill = ''
    }
  }
  choice.value = { mode: 'custom', path: prefill }
}

function commit() {
  if (draft.value !== path.value) choice.value = { mode: 'custom', path: draft.value }
}

const pickError = ref<string | null>(null)
async function pick() {
  pickError.value = null
  try {
    const picked = await api.pickBrowser()
    if (picked) choice.value = { mode: 'custom', path: picked }
  } catch (e) {
    pickError.value = t('pickFailed', { error: String(e) })
  }
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <span class="text-xs font-medium text-muted-foreground">{{ t('browser') }}</span>
    <SegmentedChoice
      :model-value="choice.mode"
      :group-label="t('browser')"
      testid-prefix="browser"
      class="w-full [&>*]:flex-1"
      :options="[
        { value: 'builtin', label: t('browserBuiltin') },
        { value: 'custom', label: t('browserOwn') },
      ]"
      @update:model-value="chooseMode"
    />
    <template v-if="path !== null">
      <div class="flex gap-2">
        <Input
          id="browser-path"
          v-model="draft"
          class="min-w-0 flex-1 font-mono text-xs"
          spellcheck="false"
          :aria-label="t('browserOwn')"
          :aria-invalid="status.kind === 'invalid'"
          @change="commit"
        />
        <Button variant="outline" data-testid="browser-pick" @click="pick">{{ t('pick') }}</Button>
      </div>
      <p
        v-if="status.kind === 'found'"
        data-testid="browser-status"
        class="text-xs text-muted-foreground"
      >
        {{ t('browserDetected', { version: status.version }) }}
      </p>
      <p v-else-if="status.kind === 'invalid'" role="alert" class="text-xs text-destructive">
        {{ t('browserInvalid') }}
      </p>
      <p v-if="pickError" role="alert" class="text-xs text-destructive">{{ pickError }}</p>
    </template>
  </div>
</template>
