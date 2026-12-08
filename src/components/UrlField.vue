<script setup lang="ts">
import { Textarea } from '@noix-dev/brix-vue'
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '../lib/api'

/** The URL text as typed. */
const urls = defineModel<string>({ required: true })
defineProps<{ disabled?: boolean }>()
const { t } = useI18n()
const error = ref<string | null>(null)

/** Appends the entries of a picked `.txt` list, one per line. */
async function loadList() {
  error.value = null
  try {
    const entries = await api.pickUrlList(t('textFiles'))
    if (entries === null || entries.length === 0) return
    const current = urls.value.trimEnd()
    const added = entries.join('\n')
    urls.value = current ? `${current}\n${added}` : added
  } catch (e) {
    error.value = t('loadListFailed', { error: String(e) })
  }
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex items-baseline justify-between">
      <label for="urls" class="text-xs font-medium text-muted-foreground">{{ t('urls') }}</label>
      <button
        type="button"
        class="text-xs text-primary hover:underline disabled:opacity-50"
        :disabled="disabled"
        @click="loadList"
      >
        {{ t('loadList') }}
      </button>
    </div>
    <Textarea
      id="urls"
      v-model="urls"
      class="min-h-24 font-mono text-xs"
      spellcheck="false"
      :disabled="disabled"
    />
    <p v-if="error" role="alert" class="text-xs text-destructive">{{ error }}</p>
  </div>
</template>
