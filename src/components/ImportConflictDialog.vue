<script setup lang="ts">
import { Button, Dialog } from '@noix-dev/brix-vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ImportChoice, ImportResult } from '../lib/types'

/** Asks how to import a file that clashes with the library; open while `result` is set. */
const props = defineProps<{ result: ImportResult | null }>()
const emit = defineEmits<{ choose: [choice: ImportChoice]; cancel: [] }>()
const { t } = useI18n()

/** The question and the two answers for each kind of conflict. */
const ask = computed(() => {
  const result = props.result
  if (!result) return null
  const { file, conflict } = result
  switch (conflict.kind) {
    case 'preset-name-exists':
      return {
        text: t('importConflictPreset', {
          name: file.kind === 'collection' ? (file.presetName ?? '') : file.name,
        }),
        choices: [
          { choice: 'link-to-existing-preset', label: t('importLink') },
          { choice: 'keep-own-settings', label: t('importOwn') },
        ] as const,
      }
    case 'collection-name-exists':
    case 'preset-file-name-exists':
      return {
        text:
          conflict.kind === 'collection-name-exists'
            ? t('importConflictCollection', { name: file.name })
            : t('importConflictPreset', { name: file.name }),
        choices: [
          { choice: 'replace', label: t('importReplace') },
          { choice: 'keep-both', label: t('importKeepBoth') },
        ] as const,
      }
    default:
      return null
  }
})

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
        @click="emit('choose', c.choice)"
      >
        {{ c.label }}
      </Button>
    </template>
  </Dialog>
</template>
