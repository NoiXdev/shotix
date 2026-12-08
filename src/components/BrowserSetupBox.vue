<script setup lang="ts">
import { Button } from '@noix-dev/brix-vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Download } from '../lib/run'

/**
 * The first-run box while the built-in browser is downloaded: its size in MB
 * and a progress bar, or why it failed with a retry.
 */
const props = defineProps<{
  /** `null` before the first progress arrives. */
  download: Download | null
  /** Why the set-up failed; `null` while it is under way. */
  error: string | null
}>()
defineEmits<{ retry: [] }>()
const { t } = useI18n()

const mb = (bytes: number) => Math.round(bytes / 1_000_000)

/** Whole percent, when the size is known. */
const percent = computed(() => {
  const d = props.download
  if (!d || !d.total) return null
  return Math.min(100, Math.round((d.received / d.total) * 100))
})

const size = computed(() => {
  const d = props.download
  if (!d) return null
  return d.total
    ? t('megabytes', { received: mb(d.received), total: mb(d.total) })
    : t('megabytesSoFar', { received: mb(d.received) })
})
</script>

<template>
  <section
    data-testid="browser-setup"
    class="flex flex-col gap-2 rounded-lg border border-border bg-muted p-3"
  >
    <template v-if="error === null">
      <div class="flex justify-between gap-3">
        <span id="browser-setup-title" class="font-medium">{{ t('browserTitle') }}</span>
        <span v-if="size" data-testid="setup-size" class="text-muted-foreground tabular-nums">
          {{ size }}
        </span>
      </div>
      <div
        role="progressbar"
        aria-labelledby="browser-setup-title"
        aria-valuemin="0"
        aria-valuemax="100"
        :aria-valuenow="percent ?? undefined"
        class="h-1.5 overflow-hidden rounded-full bg-border"
      >
        <i class="block h-full bg-primary transition-all" :style="{ width: `${percent ?? 0}%` }" />
      </div>
      <p class="text-xs text-muted-foreground">{{ t('browserText') }}</p>
    </template>
    <template v-else>
      <div role="alert" class="flex flex-col gap-1">
        <span class="font-medium text-destructive">{{ t('setupError') }}</span>
        <span class="text-xs break-words text-muted-foreground">{{ error }}</span>
      </div>
      <Button
        variant="outline"
        size="sm"
        class="self-start"
        data-testid="setup-retry"
        @click="$emit('retry')"
      >
        {{ t('retry') }}
      </Button>
    </template>
  </section>
</template>
