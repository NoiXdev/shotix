<script setup lang="ts">
import { computed, ref } from 'vue';
import {
    Button,
    Checkbox,
    Dialog,
    Dropdown,
    type DropdownItem,
    Input,
    Keycap,
    SegmentedChoice,
    Select,
    SelectContent,
    SelectItem,
    SelectTrigger,
    SelectValue,
    Switch,
    Textarea,
    UpdateNotice,
} from '@noix-dev/brix-vue';
import { provideUiLabels } from '@noix-dev/brix-core';
import { messages, type Lang } from './messages';

const params = new URLSearchParams(location.search);
const state = params.get('state') ?? 'idle';
const lang = ref<Lang>((params.get('lang') as Lang) ?? 'de');
const t = computed(() => messages[lang.value]);

provideUiLabels(() => ({
    updateTitle: t.value.updateTitle,
    updateText: t.value.updateText,
    updateReload: t.value.updateAction,
}));

const urls = ref('https://example.com/\nhttps://example.com/about/\nhttps://example.com/contact/');
const presets = ref(['1520x949', '390x774', '1920x1080']);
const sizes = ref(['1520x949', '390x774']);
const theme = ref('both');
const dpr = ref('1');
const wait = ref('0');
const mobile = ref(true);
const hide = ref('');
const cookies = ref('');
const storage = ref('');
const out = ref('~/Pictures/Screenshots');
const more = ref(params.get('more') === '1');
const updateAvailable = ref(state === 'update');
const collection = ref(state === 'empty' ? 'none' : 'website-relaunch');
const preset = ref('example');
const isModified = state === 'modified' || state === 'save';
const saveOpen = ref(state === 'save');
const saveName = ref('Stadtwerke – Relaunch');
const withSettings = ref(true);
const collections = [
    { id: 'website-relaunch', name: 'Website relaunch', urls: 12, own: false },
    { id: 'stadtwerke', name: 'Stadtwerke – Relaunch', urls: 3, own: true },
    { id: 'shop-checkout', name: 'Shop – Checkout', urls: 7, own: false },
];
const presetsList = [
    { id: 'standard', name: 'Standard' },
    { id: 'example', name: 'Firmenseiten' },
    { id: 'retina', name: 'Retina 2×' },
];
const collectionMenu = computed<DropdownItem[]>(() => [
    { kind: 'action', label: t.value.newCollection, handler: () => {} },
    { kind: 'action', label: t.value.saveAs, handler: () => (saveOpen.value = true) },
    { kind: 'action', label: t.value.rename, handler: () => {} },
    { kind: 'action', label: t.value.duplicate, handler: () => {} },
    { kind: 'separator' },
    { kind: 'action', label: t.value.importFile, handler: () => {} },
    { kind: 'action', label: t.value.exportFile, handler: () => {} },
    { kind: 'separator' },
    { kind: 'action', label: t.value.remove2, danger: true, handler: () => {} },
]);

const toggle = (size: string) => {
    sizes.value = sizes.value.includes(size) ? sizes.value.filter((s) => s !== size) : [...sizes.value, size];
};
const running = state === 'running';
const setup = state === 'setup';
const done = state === 'done';

const shots = [
    { page: 'home', width: 1520, theme: 'light', ok: true },
    { page: 'home', width: 1520, theme: 'dark', ok: true },
    { page: 'about', width: 1520, theme: 'light', ok: true },
    { page: 'about', width: 1520, theme: 'dark', ok: true },
    { page: 'contact', width: 1520, theme: 'light', ok: false, message: 'Timeout 60000 ms' },
];
const shotLabel = (s: (typeof shots)[number]) =>
    `${s.page === 'home' ? t.value.home : s.page} · ${s.width} · ${s.theme === 'dark' ? t.value.dark : t.value.light}`;
</script>

<template>
    <main class="mx-auto flex w-full max-w-[460px] min-w-0 overflow-x-hidden flex-col gap-5 p-5 text-sm text-foreground">
        <header class="flex items-center justify-between">
            <div class="flex items-center gap-2">
                <div class="grid size-7 place-items-center rounded-md bg-primary text-primary-foreground">
                    <svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="5" width="18" height="14" rx="2" /><path d="M3 9h18" /><circle cx="6" cy="7" r=".5" /></svg>
                </div>
                <span class="font-semibold">Screenshot</span>
            </div>
            <Select v-model="lang">
                <SelectTrigger class="h-8 w-auto gap-1 px-2 text-xs" :aria-label="t.language">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="de">Deutsch</SelectItem>
                    <SelectItem value="en">English</SelectItem>
                    <SelectItem value="pl">Polski</SelectItem>
                    <SelectItem value="fr">Français</SelectItem>
                </SelectContent>
            </Select>
        </header>

        <div class="flex items-center gap-2 rounded-lg border border-border bg-muted/60 p-1.5">
            <div class="min-w-0 flex-1"><Select v-model="collection">
                <SelectTrigger class="h-8 w-full border-0 bg-transparent font-medium shadow-none" :aria-label="t.collection">
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    <SelectItem value="none">{{ t.noCollection }}</SelectItem>
                    <SelectItem v-for="c in collections" :key="c.id" :value="c.id">
                        {{ c.name }}
                    </SelectItem>
                </SelectContent>
            </Select></div>
            <span v-if="isModified" class="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground"><i class="size-2 rounded-full bg-primary" /> {{ t.modified }}</span>
            <Button size="sm" :variant="isModified ? 'default' : 'ghost'" :disabled="!isModified" @click="saveOpen = true">{{ t.save }}</Button>
            <Dropdown :label="t.collectionMenu" :items="collectionMenu" align="end">
                <template #trigger>
                    <span class="px-0.5 text-base leading-none">⋯</span>
                </template>
            </Dropdown>
        </div>

        <section v-if="setup" class="flex flex-col gap-2 rounded-lg border border-border bg-muted p-3">
            <div class="flex justify-between">
                <span class="font-medium">{{ t.browserTitle }}</span>
                <span class="tabular-nums text-muted-foreground">64 / 151 MB</span>
            </div>
            <div class="h-1.5 overflow-hidden rounded-full bg-border"><i class="block h-full w-[42%] bg-primary" /></div>
            <p class="text-xs text-muted-foreground">{{ t.browserText }}</p>
        </section>

        <div class="flex flex-col gap-1.5">
            <div class="flex items-baseline justify-between">
                <label for="urls" class="text-xs font-medium text-muted-foreground">{{ t.urls }}</label>
                <button class="text-xs text-primary hover:underline">{{ t.loadList }}</button>
            </div>
            <Textarea id="urls" v-model="urls" class="min-h-24 font-mono text-xs" spellcheck="false" :disabled="running" />
        </div>

        <div class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-muted-foreground">{{ t.sizes }}</span>
            <div class="flex flex-wrap gap-1.5">
                <button
                    v-for="size in presets"
                    :key="size"
                    :aria-pressed="sizes.includes(size)"
                    class="inline-flex h-8 items-center gap-1.5 rounded-md border border-border px-2.5 tabular-nums transition-colors aria-pressed:border-primary aria-pressed:bg-primary/10 aria-pressed:text-primary"
                    @click="toggle(size)"
                >
                    {{ size.replace('x', ' × ') }}
                    <span class="opacity-50 hover:opacity-100" :title="t.remove">×</span>
                </button>
                <button class="h-8 rounded-md border border-dashed border-border px-2.5 text-muted-foreground">{{ t.custom }}</button>
            </div>
        </div>

        <div class="flex flex-col gap-1.5">
            <span class="text-xs font-medium text-muted-foreground">{{ t.theme }}</span>
            <SegmentedChoice
                v-model="theme"
                :group-label="t.theme"
                class="w-full [&>*]:flex-1"
                :options="[{ value: 'light', label: t.light }, { value: 'dark', label: t.dark }, { value: 'both', label: t.both }]"
            />
        </div>

        <div class="border-t border-border pt-3">
            <button class="flex items-center gap-1 text-xs font-medium text-muted-foreground" @click="more = !more">
                <span class="inline-block transition-transform" :class="more ? 'rotate-90' : ''">›</span> {{ t.advanced }}
            </button>
            <div v-if="more" class="mt-4 grid gap-4">
                <div class="flex flex-col gap-1.5">
                    <span class="text-xs font-medium text-muted-foreground">{{ t.preset }}</span>
                    <div class="flex gap-2">
                        <div class="min-w-0 flex-1"><Select v-model="preset">
                            <SelectTrigger class="h-9 w-full" :aria-label="t.preset"><SelectValue /></SelectTrigger>
                            <SelectContent>
                                <SelectItem v-for="p in presetsList" :key="p.id" :value="p.id">{{ p.name }}</SelectItem>
                            </SelectContent>
                        </Select></div>
                        <Button variant="outline">{{ t.saveAsPreset }}</Button>
                    </div>
                </div>
                <div class="grid grid-cols-2 gap-3">
                    <div class="flex flex-col gap-1.5">
                        <span class="text-xs font-medium text-muted-foreground">{{ t.dpr }}</span>
                        <SegmentedChoice v-model="dpr" :group-label="t.dpr" :options="[{ value: '1', label: '1×' }, { value: '2', label: '2×' }, { value: '3', label: '3×' }]" />
                    </div>
                    <div class="flex flex-col gap-1.5">
                        <label for="wait" class="text-xs font-medium text-muted-foreground">{{ t.wait }}</label>
                        <Input id="wait" v-model="wait" type="number" min="0" step="250" />
                    </div>
                </div>
                <label class="flex items-center gap-2.5">
                    <Switch v-model="mobile" size="sm" />
                    {{ t.mobile }}
                </label>
                <div class="flex flex-col gap-1.5">
                    <label for="hide" class="text-xs font-medium text-muted-foreground">{{ t.hide }}</label>
                    <Input id="hide" v-model="hide" placeholder="#chat-widget, .promo-bar" class="font-mono text-xs" />
                </div>
                <div class="grid grid-cols-2 gap-3">
                    <div class="flex flex-col gap-1.5">
                        <label for="cookies" class="text-xs font-medium text-muted-foreground">{{ t.cookies }}</label>
                        <Input id="cookies" v-model="cookies" placeholder="intro=1; consent=0" class="font-mono text-xs" />
                    </div>
                    <div class="flex flex-col gap-1.5">
                        <label for="storage" class="text-xs font-medium text-muted-foreground">{{ t.storage }}</label>
                        <Input id="storage" v-model="storage" placeholder="theme" class="font-mono text-xs" />
                    </div>
                </div>
                <div class="flex flex-col gap-1.5">
                    <label for="out" class="text-xs font-medium text-muted-foreground">{{ t.out }}</label>
                    <div class="flex gap-2">
                        <Input id="out" v-model="out" class="min-w-0 flex-1 text-xs" />
                        <Button variant="outline">{{ t.pick }}</Button>
                    </div>
                </div>
                <label class="flex items-center gap-2.5 text-muted-foreground">
                    <Switch :model-value="true" size="sm" />
                    {{ t.checkUpdates }}
                </label>
            </div>
        </div>

        <div class="flex flex-col gap-2">
            <Button v-if="!running" class="h-10 w-full text-sm font-semibold" :disabled="setup">
                {{ t.go }}
                <span class="ml-2 flex gap-0.5 opacity-70"><Keycap>⌘</Keycap><Keycap>↵</Keycap></span>
            </Button>
            <Button v-else variant="outline" class="h-10 w-full text-sm">{{ t.cancel }}</Button>
        </div>

        <section v-if="running || done" class="flex flex-col gap-2.5">
            <div class="h-1.5 overflow-hidden rounded-full bg-muted">
                <i class="block h-full bg-primary transition-all" :class="done ? 'w-full' : 'w-[37%]'" />
            </div>
            <div class="flex items-baseline justify-between gap-3 text-muted-foreground">
                <span v-if="running"><b class="font-medium text-foreground">5 {{ t.of }} 12</b> · {{ shotLabel(shots[4]) }}</span>
                <span v-else class="font-medium text-foreground">{{ t.done(11, 12) }}</span>
                <button class="shrink-0 text-primary hover:underline">{{ t.openFolder }}</button>
            </div>
            <ul class="grid gap-1 text-xs">
                <template v-for="s in done ? shots : shots.slice(0, 4)" :key="shotLabel(s)">
                    <li v-if="s.ok" class="flex gap-2 text-muted-foreground"><span class="text-success">✓</span> {{ shotLabel(s) }}</li>
                    <li v-else class="flex gap-2 text-destructive"><span>✗</span> {{ shotLabel(s) }}: {{ s.message }}</li>
                </template>
            </ul>
        </section>
    </main>
    <Dialog v-model:open="saveOpen" :title="t.saveTitle">
        <div class="grid gap-4">
            <div class="flex flex-col gap-1.5">
                <label for="save-name" class="text-xs font-medium text-muted-foreground">{{ t.name }}</label>
                <Input id="save-name" v-model="saveName" />
            </div>
            <label class="flex items-start gap-2.5">
                <Checkbox v-model="withSettings" class="mt-0.5" />
                <span class="grid gap-0.5">
                    <span>{{ t.withSettings }}</span>
                    <span class="text-xs text-muted-foreground">{{ t.withSettingsHint }}</span>
                </span>
            </label>
        </div>
        <template #footer>
            <Button variant="outline" @click="saveOpen = false">{{ t.cancel }}</Button>
            <Button @click="saveOpen = false">{{ t.save }}</Button>
        </template>
    </Dialog>
    <UpdateNotice :available="updateAvailable" @dismiss="updateAvailable = false" @reload="() => {}" />
</template>
