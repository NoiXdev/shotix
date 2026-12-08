<script setup lang="ts">
import { SegmentedChoice } from '@noix-dev/brix-vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Theme } from '../lib/types'

/** The colour schemes to capture; "both" is light and dark. */
const themes = defineModel<Theme[]>({ required: true })
const { t } = useI18n()

type Choice = Theme | 'both'

const choice = computed<Choice | ''>(() => {
  const light = themes.value.includes('light')
  const dark = themes.value.includes('dark')
  if (light && dark) return 'both'
  if (light) return 'light'
  return dark ? 'dark' : ''
})

function choose(value: string) {
  themes.value = value === 'both' ? ['light', 'dark'] : [value as Theme]
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <span class="text-xs font-medium text-muted-foreground">{{ t('theme') }}</span>
    <SegmentedChoice
      :model-value="choice"
      :group-label="t('theme')"
      testid-prefix="theme"
      class="w-full [&>*]:flex-1"
      :options="[
        { value: 'light', label: t('light') },
        { value: 'dark', label: t('dark') },
        { value: 'both', label: t('both') },
      ]"
      @update:model-value="choose"
    />
  </div>
</template>
