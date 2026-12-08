<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { addSizeChip, removeSizeChip, shownSizes } from '../lib/library'
import { useLibrary } from '../lib/useLibrary'

const { lib } = useLibrary()
const { t } = useI18n()

const library = computed(() => lib.value!)
const sizes = computed(() => shownSizes(library.value))
const selected = (size: string) => library.value.working.settings.sizes.includes(size)
const label = (size: string) => size.replace('x', ' × ')

function toggle(size: string) {
  const settings = library.value.working.settings
  settings.sizes = selected(size)
    ? settings.sizes.filter((s) => s !== size)
    : [...settings.sizes, size]
}

// "+ custom": an inline field; Enter adds a valid size, Esc cancels.
const editing = ref(false)
const draft = ref('')
const invalid = ref(false)
const field = ref<HTMLInputElement | null>(null)

async function startCustom() {
  draft.value = ''
  invalid.value = false
  editing.value = true
  await nextTick()
  field.value?.focus()
}

function commit() {
  if (!editing.value) return
  if (addSizeChip(library.value, draft.value)) {
    editing.value = false
  } else {
    invalid.value = true
  }
}

function cancel() {
  editing.value = false
}

/** Leaving the field keeps a valid size and drops anything else. */
function leave() {
  if (!editing.value) return
  addSizeChip(library.value, draft.value)
  editing.value = false
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <span class="text-xs font-medium text-muted-foreground">{{ t('sizes') }}</span>
    <div class="flex flex-wrap gap-1.5">
      <div
        v-for="size in sizes"
        :key="size"
        class="inline-flex h-8 items-center rounded-md border tabular-nums transition-colors"
        :class="selected(size) ? 'border-primary bg-primary/10 text-primary' : 'border-border'"
      >
        <button
          type="button"
          :aria-pressed="selected(size)"
          class="h-full rounded-l-md pr-1.5 pl-2.5"
          @click="toggle(size)"
        >
          {{ label(size) }}
        </button>
        <button
          type="button"
          class="h-full rounded-r-md pr-2.5 opacity-50 hover:opacity-100"
          :title="t('remove')"
          :aria-label="t('removeSize', { size: label(size) })"
          @click="removeSizeChip(library, size)"
        >
          ×
        </button>
      </div>
      <input
        v-if="editing"
        ref="field"
        v-model="draft"
        :aria-label="t('sizes')"
        :aria-invalid="invalid"
        placeholder="1280x800"
        spellcheck="false"
        class="h-8 w-28 rounded-md border border-muted-foreground bg-transparent px-2.5 font-mono text-xs outline-none placeholder:text-muted-foreground focus-visible:ring-2 focus-visible:ring-ring aria-invalid:border-destructive"
        @input="invalid = false"
        @keydown.enter.prevent="commit"
        @keydown.esc.prevent="cancel"
        @blur="leave"
      />
      <button
        v-else
        type="button"
        data-testid="size-custom"
        class="h-8 rounded-md border border-dashed border-border px-2.5 text-muted-foreground hover:text-foreground"
        @click="startCustom"
      >
        {{ t('custom') }}
      </button>
    </div>
  </div>
</template>
