<script setup lang="ts">
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@noix-dev/brix-vue'
import { useI18n } from 'vue-i18n'
import mark from '../../brand/logo/shotix-mark-mono.svg?raw'
import { LANGUAGES, type Lang } from '../i18n'

const language = defineModel<Lang>({ required: true })
const { t } = useI18n()

/** Each language by its own name, the same in every UI language. */
const ENDONYMS: Record<Lang, string> = {
  de: 'Deutsch',
  en: 'English',
  pl: 'Polski',
  fr: 'Français',
}
</script>

<template>
  <header class="flex items-center justify-between">
    <div class="flex items-center gap-2">
      <!-- The mono mark draws in currentColor; the brand red stays out of the UI.
           v-html is safe here: a bundled brand asset, never user content. -->
      <!-- eslint-disable vue/no-v-html -->
      <span
        class="grid size-7 place-items-center rounded-md bg-primary text-primary-foreground [&>svg]:size-5"
        aria-hidden="true"
        v-html="mark"
      />
      <!-- eslint-enable vue/no-v-html -->
      <span class="font-semibold">Shotix</span>
    </div>
    <Select v-model="language">
      <SelectTrigger class="h-8 w-auto gap-1 px-2 text-xs" :aria-label="t('language')">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem v-for="lang in LANGUAGES" :key="lang" :value="lang">
          {{ ENDONYMS[lang] }}
        </SelectItem>
      </SelectContent>
    </Select>
  </header>
</template>
