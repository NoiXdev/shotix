<script setup lang="ts">
import {
  Button,
  ConfirmDialog,
  Dropdown,
  type DropdownItem,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@noix-dev/brix-vue'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '../lib/api'
import {
  deleteCollection,
  duplicateCollection,
  isModified,
  renameCollection,
  saveCollection,
  selectCollection,
  selectPreset,
  settingsDifferFromPreset,
} from '../lib/library'
import type { ImportChoice, ImportResult } from '../lib/types'
import { useLibrary } from '../lib/useLibrary'
import ImportConflictDialog from './ImportConflictDialog.vue'
import SaveDialog from './SaveDialog.vue'

const { lib, flush } = useLibrary()
const { t } = useI18n()

/** The select's value for "no collection". */
const NONE = 'none'

const library = computed(() => lib.value!)
const selected = computed(() =>
  library.value.collections.find((c) => c.id === library.value.working.collectionId),
)
const modified = computed(() => isModified(library.value))
const error = ref<string | null>(null)

// Loading another collection replaces the working state, so unsaved changes
// are only dropped after asking. "No collection" only unlinks, so it never asks.
// An import opens the collection it added or replaced, and reloads the
// selected preset it replaced; `imported` names it for the notice when the
// user keeps their changes instead.
const pendingSelect = ref<{
  kind: 'collection' | 'preset'
  id: string
  imported: string | null
} | null>(null)
const notice = ref<string | null>(null)

function select(value: unknown) {
  const id = value === NONE ? null : String(value)
  if (id === library.value.working.collectionId) return
  if (id !== null && modified.value) {
    pendingSelect.value = { kind: 'collection', id, imported: null }
  } else {
    selectCollection(library.value, id)
  }
}

function discardAndSelect() {
  const pending = pendingSelect.value
  if (pending?.kind === 'collection') selectCollection(library.value, pending.id)
  if (pending?.kind === 'preset') selectPreset(library.value, pending.id)
  pendingSelect.value = null
}

function keepChanges() {
  const pending = pendingSelect.value
  if (pending?.imported != null) {
    const key = pending.kind === 'collection' ? 'importedNotOpened' : 'importedPresetNotLoaded'
    notice.value = t(key, { name: pending.imported })
  }
  pendingSelect.value = null
}

// Save, save as, new and rename share one dialog. "New" only starts with an
// empty name: like "save as", it saves what the window holds, URLs included,
// as its "Save collection" title says, so nothing typed is lost.
type Mode = 'save' | 'saveAs' | 'new' | 'rename'
const mode = ref<Mode>('save')
const dialogOpen = ref(false)

function openDialog(m: Mode) {
  mode.value = m
  dialogOpen.value = true
}

const dialog = computed(() => {
  const c = selected.value
  const name = mode.value === 'new' ? '' : (c?.name ?? '')
  if (mode.value === 'rename') return { kind: 'rename' as const, name, ownSettings: null }
  // Saving the selected collection keeps its kind of settings; anything else is new.
  const ownSettings = mode.value === 'save' && c ? c.settings !== null : null
  return { kind: 'collection' as const, name, ownSettings }
})

/** Collection names stay unique; overwriting or renaming the selected one may keep its name. */
function nameTaken(name: string) {
  const keep = mode.value === 'save' || mode.value === 'rename' ? selected.value?.id : undefined
  return library.value.collections.some((c) => c.name === name && c.id !== keep)
}

function onSave({ name, checked }: { name: string; checked: boolean }) {
  const lib = library.value
  if (mode.value === 'rename') {
    if (selected.value) renameCollection(lib, selected.value.id, name)
    return
  }
  const asNew = mode.value !== 'save' || !selected.value
  const presetId = lib.working.presetId
  if (checked || presetId === null) {
    saveCollection(lib, { name, asNew, withSettings: true })
  } else {
    saveCollection(lib, { name, asNew, withSettings: false, presetId })
  }
}

function duplicate() {
  const c = selected.value
  if (!c) return
  const names = new Set(library.value.collections.map((c) => c.name))
  let name = t('copyName', { name: c.name })
  for (let n = 2; names.has(name); n++) name = t('copyNameNumbered', { name: c.name, n })
  const id = duplicateCollection(library.value, c.id, name)
  // The copy equals the original, so the working state (edits included) moves over.
  if (id) library.value.working.collectionId = id
}

const confirmDelete = ref(false)
/** Kept while the dialog closes, after the collection is gone. */
const deleteName = ref('')
function askDelete() {
  deleteName.value = selected.value?.name ?? ''
  confirmDelete.value = true
}
function doDelete() {
  if (selected.value) deleteCollection(library.value, selected.value.id)
  confirmDelete.value = false
}

async function exportSelected() {
  if (!selected.value) return
  try {
    await api.exportExchange(library.value, 'collection', selected.value.id)
  } catch (e) {
    error.value = t('exportFailed', { error: String(e) })
  }
}

// Import: the backend checks the file against the session's library, so
// pending edits are handed over first. A conflict is asked about.
const pendingImport = ref<ImportResult | null>(null)

async function startImport() {
  try {
    await flush()
    const result = await api.importExchange()
    if (!result) return
    if (result.conflict.kind === 'none') await applyImport(result, 'keep-both', false)
    else pendingImport.value = result
  } catch (e) {
    error.value = t('importFailed', { error: String(e) })
  }
}

async function applyImport(result: ImportResult, choice: ImportChoice, link: boolean) {
  pendingImport.value = null
  try {
    const before = new Set(library.value.collections.map((c) => c.id))
    // Judged before the import: replacing the selected collection changes what
    // the working state is compared with, not what the user edited.
    const hadChanges = isModified(library.value)
    const settingsChanged = settingsDifferFromPreset(library.value)
    const next = await api.applyImport(library.value, result.file, choice, link)
    lib.value = next
    if (result.file.kind === 'preset') {
      // Replacing the selected preset keeps its id: the working settings
      // follow it, as they would after selecting it again.
      const { conflict } = result
      if (conflict.kind !== 'preset-file-name-exists' || choice !== 'replace') return
      if (next.working.presetId !== conflict.presetId) return
      const p = { kind: 'preset' as const, id: conflict.presetId, imported: result.file.name }
      if (settingsChanged) pendingSelect.value = p
      else selectPreset(next, p.id)
      return
    }
    const id =
      result.conflict.kind === 'collection-name-exists' && choice === 'replace'
        ? result.conflict.collectionId
        : next.collections.find((c) => !before.has(c.id))?.id
    const imported = next.collections.find((c) => c.id === id)
    if (!imported) return
    // Always (re)load it, even when it is the selected one being replaced.
    if (hadChanges) {
      pendingSelect.value = { kind: 'collection', id: imported.id, imported: imported.name }
    } else {
      selectCollection(next, imported.id)
    }
  } catch (e) {
    error.value = t('importFailed', { error: String(e) })
  }
}

const menu = computed<DropdownItem[]>(() => {
  const none = !selected.value
  return [
    { kind: 'action', label: t('newCollection'), handler: () => openDialog('new') },
    { kind: 'action', label: t('saveAs'), handler: () => openDialog('saveAs') },
    { kind: 'action', label: t('rename'), disabled: none, handler: () => openDialog('rename') },
    { kind: 'action', label: t('duplicate'), disabled: none, handler: duplicate },
    { kind: 'separator' },
    { kind: 'action', label: t('importFile'), handler: () => void startImport() },
    {
      kind: 'action',
      label: t('exportFile'),
      disabled: none,
      handler: () => void exportSelected(),
    },
    { kind: 'separator' },
    {
      kind: 'action',
      label: t('delete'),
      danger: true,
      disabled: none,
      handler: askDelete,
    },
  ]
})

/** Every menu action starts afresh. */
function clearError() {
  error.value = null
  notice.value = null
}
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <div class="flex items-center gap-2 rounded-lg border border-border bg-muted/60 p-1.5">
      <div class="min-w-0 flex-1">
        <Select :model-value="library.working.collectionId ?? NONE" @update:model-value="select">
          <SelectTrigger
            class="h-8 w-full border-0 bg-transparent font-medium shadow-none"
            :aria-label="t('collection')"
          >
            <!-- Named here: the select keeps an option's old label after a rename. -->
            <SelectValue>{{ selected?.name ?? t('noCollection') }}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem :value="NONE">{{ t('noCollection') }}</SelectItem>
            <SelectItem v-for="c in library.collections" :key="c.id" :value="c.id">
              {{ c.name }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <span
        v-if="modified"
        class="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground"
      >
        <i class="size-2 rounded-full bg-primary" /> {{ t('modified') }}
      </span>
      <Button
        size="sm"
        data-testid="collection-save"
        :variant="modified ? 'default' : 'ghost'"
        :disabled="!modified"
        @click="openDialog('save')"
      >
        {{ t('save') }}
      </Button>
      <Dropdown
        :label="t('collectionMenu')"
        :items="menu"
        align="end"
        @update:open="(o: boolean) => o && clearError()"
      >
        <template #trigger>
          <span class="px-0.5 text-base leading-none">⋯</span>
        </template>
      </Dropdown>
    </div>
    <p v-if="error" role="alert" class="text-xs text-destructive">{{ error }}</p>
    <p
      v-if="notice"
      data-testid="collection-notice"
      role="status"
      class="text-xs text-muted-foreground"
    >
      {{ notice }}
    </p>
    <SaveDialog
      v-model:open="dialogOpen"
      :kind="dialog.kind"
      :name="dialog.name"
      :own-settings="dialog.ownSettings"
      :preset-selected="library.working.presetId !== null"
      :settings-differ="settingsDifferFromPreset(library)"
      :is-taken="nameTaken"
      @save="onSave"
    />
    <ConfirmDialog
      :open="pendingSelect !== null"
      :title="t('discardChanges')"
      :confirm-label="t('discard')"
      tone="danger"
      @update:open="(o: boolean) => !o && keepChanges()"
      @confirm="discardAndSelect"
    />
    <ConfirmDialog
      v-model:open="confirmDelete"
      :title="t('delete')"
      :description="t('deleteConfirm', { name: deleteName })"
      :confirm-label="t('delete')"
      tone="danger"
      @confirm="doDelete"
    />
    <ImportConflictDialog
      :result="pendingImport"
      @choose="(choice, link) => pendingImport && applyImport(pendingImport, choice, link)"
      @cancel="pendingImport = null"
    />
  </div>
</template>
