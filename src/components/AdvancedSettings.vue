<script setup lang="ts">
import {
  Button,
  ConfirmDialog,
  Dropdown,
  type DropdownItem,
  Input,
  SegmentedChoice,
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from '@noix-dev/brix-vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import * as api from '../lib/api'
import {
  deletePreset,
  formatCookies,
  parseCookieList,
  savePreset,
  selectPreset,
  splitHide,
} from '../lib/library'
import { useLibrary } from '../lib/useLibrary'
import BrowserSetting from './BrowserSetting.vue'
import SaveDialog from './SaveDialog.vue'

const { lib } = useLibrary()
const { t } = useI18n()

const library = computed(() => lib.value!)
const settings = computed(() => library.value.working.settings)

// Collapsed by default; the open state outlives the window.
const OPEN_KEY = 'shotix.advanced-open'
const open = ref(localStorage.getItem(OPEN_KEY) === '1')
watch(open, (v) => localStorage.setItem(OPEN_KEY, v ? '1' : '0'))

// Preset
const preset = computed(() =>
  library.value.presets.find((p) => p.id === library.value.working.presetId),
)
const presetDialog = ref(false)
const confirmDelete = ref(false)
/** Kept while the dialog closes, after the preset is gone. */
const deleteName = ref('')
const presetNotice = ref<string | null>(null)

function onPresetSave({ name, checked }: { name: string; checked: boolean }) {
  savePreset(library.value, { name, asNew: checked })
}

const presetMenu = computed<DropdownItem[]>(() => [
  {
    kind: 'action',
    label: t('exportFile'),
    disabled: !preset.value,
    handler: () => void exportPreset(),
  },
  { kind: 'separator' },
  {
    kind: 'action',
    label: t('delete'),
    danger: true,
    disabled: !preset.value,
    handler: askDelete,
  },
])

async function exportPreset() {
  presetNotice.value = null
  if (!preset.value) return
  try {
    await api.exportExchange(library.value, 'preset', preset.value.id)
  } catch (e) {
    presetNotice.value = String(e)
  }
}

function askDelete() {
  presetNotice.value = null
  if (library.value.presets.length <= 1) {
    presetNotice.value = t('lastPresetHint')
    return
  }
  deleteName.value = preset.value?.name ?? ''
  confirmDelete.value = true
}

function doDelete() {
  if (preset.value) deletePreset(library.value, preset.value.id)
  confirmDelete.value = false
}

// Numbers
const dpr = computed(() => String(settings.value.dpr))
function setWait(value: string | number) {
  const n = Number(value)
  if (Number.isInteger(n) && n >= 0) settings.value.wait = n
}

// Text fields with their own syntax keep the text as typed and write the
// settings when it parses; a preset or collection switch refills them.
const hideText = ref(settings.value.hide.join(', '))
watch(
  () => settings.value.hide,
  (hide) => {
    if (splitHide(hideText.value).join('\n') !== hide.join('\n')) hideText.value = hide.join(', ')
  },
)
function setHide(text: string | number) {
  hideText.value = String(text)
  settings.value.hide = splitHide(hideText.value)
}

const cookieText = ref(formatCookies(settings.value.cookies))
const cookieError = ref<string | null>(null)
watch(
  () => settings.value.cookies,
  (cookies) => {
    const typed = parseCookieList(cookieText.value)
    if (!typed.ok || formatCookies(typed.cookies) !== formatCookies(cookies)) {
      cookieText.value = formatCookies(cookies)
      cookieError.value = null
    }
  },
)
function setCookies(text: string | number) {
  cookieText.value = String(text)
  const parsed = parseCookieList(cookieText.value)
  if (parsed.ok) {
    cookieError.value = null
    settings.value.cookies = parsed.cookies
  } else {
    // The last valid cookies stay until the field parses again.
    cookieError.value = t('invalidCookie', { cookie: parsed.invalid })
  }
}

/** An empty key is no key (`null`), never `""`. */
function setStorageKey(value: string | number) {
  const key = String(value)
  settings.value.storageThemeKey = key.trim() === '' ? null : key
}

const outError = ref<string | null>(null)
async function pickOut() {
  outError.value = null
  try {
    const folder = await api.pickFolder()
    if (folder) settings.value.out = folder
  } catch (e) {
    outError.value = String(e)
  }
}
</script>

<template>
  <div class="border-t border-border pt-3">
    <button
      type="button"
      data-testid="advanced-toggle"
      class="flex items-center gap-1 text-xs font-medium text-muted-foreground"
      :aria-expanded="open"
      @click="open = !open"
    >
      <span class="inline-block transition-transform" :class="open ? 'rotate-90' : ''">›</span>
      {{ t('advanced') }}
    </button>
    <div v-if="open" class="mt-4 grid gap-4">
      <div class="flex flex-col gap-1.5">
        <span class="text-xs font-medium text-muted-foreground">{{ t('preset') }}</span>
        <div class="flex gap-2">
          <div class="min-w-0 flex-1">
            <Select
              :model-value="library.working.presetId ?? undefined"
              @update:model-value="(id) => selectPreset(library, String(id))"
            >
              <SelectTrigger class="h-9 w-full" :aria-label="t('preset')">
                <SelectValue :placeholder="t('ownSettings')" />
              </SelectTrigger>
              <SelectContent>
                <SelectItem v-for="p in library.presets" :key="p.id" :value="p.id">
                  {{ p.name }}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <Button variant="outline" data-testid="preset-save" @click="presetDialog = true">
            {{ t('saveAsPreset') }}
          </Button>
          <Dropdown :label="t('presetMenu')" :items="presetMenu" align="end">
            <template #trigger>
              <span class="px-0.5 text-base leading-none">⋯</span>
            </template>
          </Dropdown>
        </div>
        <p v-if="presetNotice" role="status" class="text-xs text-muted-foreground">
          {{ presetNotice }}
        </p>
      </div>
      <div class="grid grid-cols-2 gap-3">
        <div class="flex flex-col gap-1.5">
          <span class="text-xs font-medium text-muted-foreground">{{ t('dpr') }}</span>
          <SegmentedChoice
            :model-value="dpr"
            :group-label="t('dpr')"
            testid-prefix="dpr"
            :options="[
              { value: '1', label: '1×' },
              { value: '2', label: '2×' },
              { value: '3', label: '3×' },
            ]"
            @update:model-value="(v) => (settings.dpr = Number(v))"
          />
        </div>
        <div class="flex flex-col gap-1.5">
          <label for="wait" class="text-xs font-medium text-muted-foreground">{{
            t('wait')
          }}</label>
          <Input
            id="wait"
            :model-value="settings.wait"
            type="number"
            min="0"
            step="250"
            @update:model-value="setWait"
          />
        </div>
      </div>
      <label class="flex items-center gap-2.5">
        <Switch v-model="settings.mobile" size="sm" />
        {{ t('mobile') }}
      </label>
      <div class="flex flex-col gap-1.5">
        <label for="hide" class="text-xs font-medium text-muted-foreground">{{ t('hide') }}</label>
        <Input
          id="hide"
          :model-value="hideText"
          placeholder="#chat-widget, .promo-bar"
          class="font-mono text-xs"
          spellcheck="false"
          @update:model-value="setHide"
        />
      </div>
      <div class="grid grid-cols-2 gap-3">
        <div class="flex flex-col gap-1.5">
          <label for="cookies" class="text-xs font-medium text-muted-foreground">{{
            t('cookies')
          }}</label>
          <Input
            id="cookies"
            :model-value="cookieText"
            placeholder="intro=1; consent=0"
            class="font-mono text-xs"
            spellcheck="false"
            :aria-invalid="cookieError !== null"
            aria-describedby="cookies-error"
            @update:model-value="setCookies"
          />
          <p v-if="cookieError" id="cookies-error" role="alert" class="text-xs text-destructive">
            {{ cookieError }}
          </p>
        </div>
        <div class="flex flex-col gap-1.5">
          <label for="storage" class="text-xs font-medium text-muted-foreground">{{
            t('storage')
          }}</label>
          <Input
            id="storage"
            :model-value="settings.storageThemeKey ?? ''"
            placeholder="theme"
            class="font-mono text-xs"
            spellcheck="false"
            @update:model-value="setStorageKey"
          />
        </div>
      </div>
      <div class="flex flex-col gap-1.5">
        <label for="out" class="text-xs font-medium text-muted-foreground">{{ t('out') }}</label>
        <div class="flex gap-2">
          <Input id="out" v-model="settings.out" class="min-w-0 flex-1 text-xs" />
          <Button variant="outline" data-testid="out-pick" @click="pickOut">{{ t('pick') }}</Button>
        </div>
        <p v-if="outError" role="alert" class="text-xs text-destructive">{{ outError }}</p>
      </div>
      <label class="flex items-center gap-2.5 text-muted-foreground">
        <Switch v-model="library.updateCheck" size="sm" data-testid="update-check" />
        {{ t('checkUpdates') }}
      </label>
      <BrowserSetting v-model="library.browser" />
    </div>
    <SaveDialog
      v-model:open="presetDialog"
      kind="preset"
      :name="preset?.name ?? ''"
      :preset-selected="preset !== undefined"
      @save="onPresetSave"
    />
    <ConfirmDialog
      v-model:open="confirmDelete"
      :title="t('delete')"
      :description="t('deleteConfirm', { name: deleteName })"
      :confirm-label="t('delete')"
      tone="danger"
      @confirm="doDelete"
    />
  </div>
</template>
