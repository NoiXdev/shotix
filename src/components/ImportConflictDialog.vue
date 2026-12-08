<script setup lang="ts">
import { Button, Dialog } from '@noix-dev/brix-vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ImportChoice, ImportResult } from '../lib/types'

/**
 * Asks how to import a file that clashes with the library; open while
 * `result` is set. A collection whose name and preset name both exist is
 * asked about in two steps: replace or keep both, then link the existing
 * preset or keep its own settings. `link` carries the second answer.
 */
const props = defineProps<{ result: ImportResult | null }>()
const emit = defineEmits<{ choose: [choice: ImportChoice, link: boolean]; cancel: [] }>()
const { t } = useI18n()

/** The answer to the first of two questions, while the second is asked. */
const first = ref<ImportChoice | null>(null)
watch(
  () => props.result,
  () => (first.value = null),
)

type Choice = { choice: ImportChoice; label: string }

/** The question and the two answers for each kind of conflict. */
const ask = computed<{ text: string; choices: Choice[] } | null>(() => {
  const result = props.result
  if (!result) return null
  const { file, conflict } = result
  const presetName = file.kind === 'collection' ? (file.presetName ?? '') : file.name
  const linkQuestion = {
    text: t('importConflictPreset', { name: presetName }),
    choices: [
      { choice: 'link-to-existing-preset', label: t('importLink') },
      { choice: 'keep-own-settings', label: t('importOwn') },
    ] satisfies Choice[],
  }
  const nameQuestion = (text: string) => ({
    text,
    choices: [
      { choice: 'replace', label: t('importReplace') },
      { choice: 'keep-both', label: t('importKeepBoth') },
    ] satisfies Choice[],
  })
  switch (conflict.kind) {
    case 'preset-name-exists':
      return linkQuestion
    case 'collection-name-exists':
      return first.value === null
        ? nameQuestion(t('importConflictCollection', { name: file.name }))
        : linkQuestion
    case 'preset-file-name-exists':
      return nameQuestion(t('importConflictPreset', { name: file.name }))
    default:
      return null
  }
})

function choose(choice: ImportChoice) {
  const conflict = props.result?.conflict
  if (first.value !== null) {
    emit('choose', first.value, choice === 'link-to-existing-preset')
  } else if (conflict?.kind === 'collection-name-exists' && conflict.presetId !== null) {
    first.value = choice
  } else {
    emit('choose', choice, false)
  }
}

function close(open: boolean) {
  if (!open) emit('cancel')
}
</script>

<template>
  <Dialog :open="ask !== null" :title="t('importTitle')" @update:open="close">
    <p v-if="ask">{{ ask.text }}</p>
    <template #footer>
      <Button
        v-for="(c, i) in ask?.choices ?? []"
        :key="c.choice"
        :variant="i === 0 ? 'outline' : 'default'"
        :data-testid="`import-${c.choice}`"
        @click="choose(c.choice)"
      >
        {{ c.label }}
      </Button>
    </template>
  </Dialog>
</template>
