import type { UiLabels } from '@noix-dev/brix-core'
import deBrix from '@noix-dev/brix-core/catalogues/de.json'
import enBrix from '@noix-dev/brix-core/catalogues/en.json'
import { createI18n } from 'vue-i18n'
import de from './locales/de'
import en, { type Messages } from './locales/en'
import fr from './locales/fr'
import pl from './locales/pl'

export const LANGUAGES = ['de', 'en', 'pl', 'fr'] as const
export type Lang = (typeof LANGUAGES)[number]
export type MessageKey = keyof Messages

export const messages: Record<Lang, Messages> = { de, en, pl, fr }

/** The labels of the macOS app menu, which the backend builds the menu from. */
export type MenuLabels = Messages['menu']

/** The menu labels of `lang`: its catalogue's `menu` section. */
export function menuLabels(lang: Lang): MenuLabels {
  return messages[lang].menu
}

function isLang(value: unknown): value is Lang {
  return (LANGUAGES as readonly unknown[]).includes(value)
}

/**
 * The UI language: the saved choice if the app knows it, otherwise the
 * system language by prefix (`pl-PL` → `pl`), otherwise English.
 */
export function detectLanguage(nav: string, saved?: string | null): Lang {
  if (isLang(saved)) return saved
  const prefix = nav.toLowerCase().split(/[-_]/)[0]
  return isLang(prefix) ? prefix : 'en'
}

/** Picks the plural form; `choices` is the number of forms in the message. */
type PluralRule = (count: number, choices: number) => number

/** Polish: one, few (2–4, 22–24 … but not 12–14), many (0, 5–21, …). */
export const polish: PluralRule = (count, choices) => {
  const n = Math.abs(count)
  if (choices < 3) return n === 1 ? 0 : Math.min(1, choices - 1)
  if (n === 1) return 0
  const lastDigit = n % 10
  const lastTwo = n % 100
  return lastDigit >= 2 && lastDigit <= 4 && (lastTwo < 12 || lastTwo > 14) ? 1 : 2
}

/** French counts 0 and 1 as singular. */
const french: PluralRule = (count, choices) => (Math.abs(count) <= 1 ? 0 : Math.min(1, choices - 1))

export const i18n = createI18n<[Messages], Lang, false>({
  legacy: false,
  locale: 'en',
  fallbackLocale: 'en',
  messages,
  pluralRules: { pl: polish, fr: french },
})

/** What `brixLabels` needs from vue-i18n's `t`. */
export type Translate = (key: MessageKey, named: Record<string, unknown>) => string

/**
 * The brix labels the brix components the app uses can render: `Dialog`
 * (`close`), `ConfirmDialog` (`cancel`, `confirm`) and `UpdateNotice` (the
 * rest). Button, Checkbox, Dropdown, Input, Keycap, SegmentedChoice, Select*,
 * Switch and Textarea render none. brix ships no pl/fr catalogue, so
 * `brixLabels` must cover each of these.
 */
export const BRIX_LABEL_KEYS = [
  'cancel',
  'close',
  'confirm',
  'dismiss',
  'updateTitle',
  'updateText',
  'updateReload',
] as const satisfies readonly (keyof UiLabels)[]
export type BrixLabelKey = (typeof BRIX_LABEL_KEYS)[number]

/** brix's own catalogue for the language: de and en ship with brix, pl and fr do not. */
export function brixCatalogue(lang: Lang): Partial<UiLabels> {
  switch (lang) {
    case 'de':
      return deBrix
    case 'en':
      return enBrix
    default:
      return {}
  }
}

/**
 * The app's wording for every brix label it renders, laid over
 * `brixCatalogue(lang)`. The update notice reads "Version {v} is out / You are
 * on {current}. / Download"; brix renders labels as they are, so the versions
 * are filled in here and are required.
 */
export function brixLabels(
  t: Translate,
  update: { v: string; current: string },
): Pick<UiLabels, BrixLabelKey> {
  return {
    cancel: t('cancel', {}),
    close: t('close', {}),
    confirm: t('confirm', {}),
    dismiss: t('dismiss', {}),
    updateTitle: t('updateTitle', { v: update.v }),
    updateText: t('updateText', { current: update.current }),
    updateReload: t('updateAction', {}),
  }
}
