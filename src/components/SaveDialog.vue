<script setup lang="ts">
import { Button, Checkbox, Dialog, Input } from '@noix-dev/brix-vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'

/**
 * Asks for a name, and for a collection or preset the one choice that goes
 * with it:
 * - `collection`: "save settings with it". Ticked for a new collection
 *   (`ownSettings` null); for an existing one, ticked when it has its own
 *   settings. Without a selected preset to link, it stays ticked.
 * - `preset`: "save as a new preset". Off when a preset is selected (it is
 *   then updated), forced on without one.
 * - `rename`: the name only.
 */
const props = defineProps<{
  kind: 'collection' | 'preset' | 'rename'
  /** The name the field starts with. */
  name: string
  /** `collection`: null for a new collection, else whether it has its own settings. */
  ownSettings?: boolean | null
  /** Whether a preset is selected (to link, or to update). */
  presetSelected?: boolean
  /** Whether saving under `name` (trimmed) with the checkbox as `checked` would clash. */
  isTaken?: (name: string, checked: boolean) => boolean
  /**
   * `collection`: whether the working settings differ from the preset an
   * unticked save links. Unticked, those changes stay unsaved: a hint says so.
   */
  settingsDiffer?: boolean
}>()
const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ save: [value: { name: string; checked: boolean }] }>()
const { t } = useI18n()

const draft = ref('')
const checked = ref(false)

/** The checkbox's choice cannot be changed. */
const forced = computed(() => props.kind !== 'rename' && !props.presetSelected)

function reset() {
  draft.value = props.name
  checked.value = forced.value || (props.kind === 'collection' && (props.ownSettings ?? true))
}

watch(open, (isOpen) => isOpen && reset(), { immediate: true })

const title = computed(() =>
  props.kind === 'collection'
    ? t('saveTitle')
    : props.kind === 'preset'
      ? t('presetSaveTitle')
      : t('renameTitle'),
)

/** Unticked, the collection links the preset and the changed settings are not saved. */
const unsavedSettings = computed(
  () => props.kind === 'collection' && !checked.value && !forced.value && props.settingsDiffer,
)

const taken = computed(() => props.isTaken?.(draft.value.trim(), checked.value) ?? false)
const valid = computed(() => draft.value.trim() !== '' && !taken.value)

function save() {
  if (!valid.value) return
  emit('save', { name: draft.value.trim(), checked: checked.value })
  open.value = false
}
</script>

<template>
  <Dialog v-model:open="open" :title="title">
    <!-- Enter in the name field saves (implicit submission of a one-field form). -->
    <form class="grid gap-4" @submit.prevent="save">
      <div class="flex flex-col gap-1.5">
        <label for="save-name" class="text-xs font-medium text-muted-foreground">{{
          t('name')
        }}</label>
        <Input
          id="save-name"
          v-model="draft"
          autocomplete="off"
          :aria-invalid="taken"
          aria-describedby="save-name-error"
        />
        <p v-if="taken" id="save-name-error" role="alert" class="text-xs text-destructive">
          {{ t('nameExists') }}
        </p>
      </div>
      <label v-if="kind !== 'rename'" class="flex items-start gap-2.5">
        <Checkbox v-model="checked" class="mt-0.5" :disabled="forced" />
        <span class="grid gap-0.5">
          <span>{{ kind === 'collection' ? t('withSettings') : t('asNewPreset') }}</span>
          <span v-if="kind === 'collection'" class="text-xs text-muted-foreground">{{
            forced ? t('withSettingsForced') : t('withSettingsHint')
          }}</span>
        </span>
      </label>
      <p v-if="unsavedSettings" data-testid="unsaved-settings" class="text-xs text-foreground">
        {{ t('unsavedSettingsHint') }}
      </p>
    </form>
    <template #footer>
      <Button variant="outline" @click="open = false">{{ t('cancel') }}</Button>
      <Button :disabled="!valid" @click="save">{{ t('save') }}</Button>
    </template>
  </Dialog>
</template>
