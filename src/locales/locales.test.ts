import { DEFAULT_UI_LABELS, mergeUiLabels } from '@noix-dev/brix-core'
import deBrix from '@noix-dev/brix-core/catalogues/de.json'
import enBrix from '@noix-dev/brix-core/catalogues/en.json'
import { afterEach, describe, expect, it } from 'vitest'
import infoPlist from '../../src-tauri/Info.plist?raw'
import menuFixture from '../../src-tauri/tests/fixtures/menu-labels.json'
import {
  BRIX_LABEL_KEYS,
  LANGUAGES,
  brixCatalogue,
  brixLabels,
  detectLanguage,
  i18n,
  menuLabels,
  polish,
  messages,
  type Lang,
} from '../i18n'

/** Every leaf of a catalogue as `[dotted.key, value]`, however deep it is nested. */
function leaves(node: unknown, prefix = ''): [string, unknown][] {
  if (node === null || typeof node !== 'object') return [[prefix, node]]
  return Object.entries(node).flatMap(([key, value]) =>
    leaves(value, prefix ? `${prefix}.${key}` : key),
  )
}

function placeholders(text: string): string[] {
  return [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort()
}

/** A value for every placeholder the catalogues use. */
const NAMED = {
  n: 2,
  ok: 1,
  total: 2,
  v: '1.3.0',
  current: '1.2.1',
  url: 'example',
  name: 'Site',
  version: 'Browser 131',
  error: 'denied',
  path: '/tmp/x',
  cookie: 'novalue',
  size: '390 × 774',
  received: 64,
  shot: 'about · 1520 · Light',
  message: 'Timeout',
}

function use(lang: Lang) {
  i18n.global.locale.value = lang
  return i18n.global.t
}

afterEach(() => {
  i18n.global.locale.value = 'en'
})

describe('catalogues', () => {
  it('all catalogues have identical key sets', () => {
    const keys = (lang: Lang) =>
      leaves(messages[lang])
        .map(([key]) => key)
        .sort()
    for (const lang of LANGUAGES) expect(keys(lang), lang).toEqual(keys('en'))
  })

  it('no empty strings', () => {
    for (const lang of LANGUAGES) {
      for (const [key, value] of leaves(messages[lang])) {
        expect(typeof value, `${lang}.${key}`).toBe('string')
        // Every plural form counts, not only the message as a whole.
        for (const form of (value as string).split('|')) {
          expect(form.trim(), `${lang}.${key}`).not.toBe('')
        }
      }
    }
  })

  it('placeholders match across languages', () => {
    const reference = new Map(leaves(messages.en) as [string, string][])
    for (const lang of LANGUAGES) {
      for (const [key, value] of leaves(messages[lang]) as [string, string][]) {
        expect(placeholders(value), `${lang}.${key}`).toEqual(placeholders(reference.get(key)!))
      }
    }
  })

  it('carries every key the app needs', () => {
    const required = [
      'advanced',
      'browser',
      'browserBuiltin',
      'browserOwn',
      'browserDetected',
      'browserInvalid',
      'setupError',
      'retry',
      'readOnlyNotice',
      'recoveryFailedNotice',
      'recoveredNotice',
      'cancelled',
      'noUrl',
      'invalidUrl',
      'noSize',
      'noTheme',
      'importConflictPreset',
      'importConflictCollection',
      'importLink',
      'importOwn',
      'importReplace',
      'importKeepBoth',
      'deleteConfirm',
      'lastPresetHint',
      'presetSaveTitle',
      'busy',
      'renameTitle',
      'copyName',
      'presetMenu',
      'asNewPreset',
      'invalidCookie',
      'confirm',
      'importTitle',
      'discardChanges',
      'discard',
      'nameExists',
      'copyNameNumbered',
      'saveFailed',
      'withSettingsForced',
      'invalidWait',
      'removeSize',
      'importedNotOpened',
      'runFailed',
      'megabytes',
      'megabytesSoFar',
      'shotMessage',
      'menu',
      'ctrlKey',
      'exportFailed',
      'importFailed',
      'loadListFailed',
      'pickFailed',
      'openFailed',
      'cancelFailed',
      'textFiles',
    ]
    for (const key of required) expect(messages.en, key).toHaveProperty(key)
    // `more` became `advanced`; `usesPreset` was never shown.
    expect(messages.en).not.toHaveProperty('more')
    expect(messages.en).not.toHaveProperty('usesPreset')
  })

  it('every message compiles and renders without leftover syntax', () => {
    for (const lang of LANGUAGES) {
      const t = use(lang)
      for (const [key] of leaves(messages[lang])) {
        const text = t(key, NAMED, 2)
        expect(text, `${lang}.${key}`).not.toMatch(/[{}|@]/)
        expect(text.trim(), `${lang}.${key}`).not.toBe('')
      }
    }
  })

  it('user-facing strings do not name the tech stack', () => {
    const stack = /\b(tauri|rust|chromium|cdp|vue|devtools|webview)\b/i
    for (const lang of LANGUAGES) {
      for (const [key, value] of leaves(messages[lang]) as [string, string][]) {
        expect(value, `${lang}.${key}`).not.toMatch(stack)
      }
    }
  })

  it('uses the typography of each language', () => {
    // Straight quotes never appear; each language has its own pair.
    const quotes: Record<Lang, RegExp> = {
      de: /„[^„“”«»]*“/,
      en: /“[^„“”«»]*”/,
      pl: /„[^„“”«»]*”/,
      fr: /«\u202f[^„“”«»]*\u202f»/,
    }
    for (const lang of LANGUAGES) {
      for (const [key, value] of leaves(messages[lang]) as [string, string][]) {
        const where = `${lang}.${key}`
        expect(value, where).not.toMatch(/["]/)
        if (/[„“”«»]/.test(value)) expect(value, where).toMatch(quotes[lang])
        if (lang === 'fr') {
          // A no-break space before a colon, a narrow one before ; ! ?
          expect(value, where).not.toMatch(/[^\u00a0]:/)
          expect(value, where).not.toMatch(/[^\u202f][;!?]/)
          expect(value, where).not.toMatch(/'/)
        }
      }
    }
  })
})

describe('plurals', () => {
  it('Polish has three forms', () => {
    // one, few (2–4, 22–24 but not 12–14), many
    const form = (n: number) => polish(n, 3)
    expect([1, 3, 5, 12, 22, 0, 104, 114].map(form)).toEqual([0, 1, 2, 2, 1, 2, 1, 2])
    expect(polish(1, 2)).toBe(0)
    expect(polish(5, 2)).toBe(1)
    const t = use('pl')
    expect(t('done', { ok: 1, total: 1 }, 1)).toBe('Gotowe: 1 z 1 zrzutu')
    expect(t('done', { ok: 2, total: 5 }, 5)).toBe('Gotowe: 2 z 5 zrzutów')
  })

  it('English and German count one and many', () => {
    expect(use('en')('done', { ok: 1, total: 1 }, 1)).toBe('1 of 1 image done')
    expect(use('en')('done', { ok: 0, total: 0 }, 0)).toBe('0 of 0 images done')
    expect(use('de')('done', { ok: 1, total: 1 }, 1)).toBe('1 von 1 Bild fertig')
    expect(use('de')('done', { ok: 2, total: 5 }, 5)).toBe('2 von 5 Bildern fertig')
  })
})

describe('detectLanguage', () => {
  it('matches the prefix of the system language', () => {
    expect(detectLanguage('pl-PL')).toBe('pl')
    expect(detectLanguage('de')).toBe('de')
    expect(detectLanguage('fr_CA')).toBe('fr')
    expect(detectLanguage('EN-gb')).toBe('en')
  })

  it('falls back to English', () => {
    expect(detectLanguage('pt-BR')).toBe('en')
    expect(detectLanguage('')).toBe('en')
  })

  it('saved wins', () => {
    expect(detectLanguage('pl-PL', 'fr')).toBe('fr')
    expect(detectLanguage('de-DE', null)).toBe('de')
    // A value the app does not know is ignored.
    expect(detectLanguage('de-DE', 'es')).toBe('de')
  })
})

describe('brix labels', () => {
  it('brixCatalogue is the shipped catalogue for de and en, empty for pl and fr', () => {
    expect(brixCatalogue('de')).toEqual(deBrix)
    expect(brixCatalogue('en')).toEqual(enBrix)
    expect(brixCatalogue('pl')).toEqual({})
    expect(brixCatalogue('fr')).toEqual({})
  })

  it('the update notice reads "Version X is out / You are on Y / Download"', () => {
    const labels = brixLabels(use('en'), { v: '1.3.0', current: '1.2.1' })
    expect(labels.updateTitle).toBe('Version 1.3.0 is out')
    expect(labels.updateText).toBe('You are on 1.2.1.')
    expect(labels.updateReload).toBe('Download')
    expect(brixLabels(use('de'), { v: '1.3.0', current: '1.2.1' }).updateTitle).toBe(
      'Version 1.3.0 ist da',
    )
    // Forgetting the versions is a type error (checked by vue-tsc, never run).
    // @ts-expect-error the update versions are required
    const forgotten = () => brixLabels(use('en'))
    expect(typeof forgotten).toBe('function')
  })

  it('covers every brix label the app renders in pl and fr', () => {
    for (const lang of ['pl', 'fr'] as const) {
      const labels = mergeUiLabels({
        ...brixCatalogue(lang),
        ...brixLabels(use(lang), { v: '1.3.0', current: '1.2.1' }),
      })
      for (const key of BRIX_LABEL_KEYS) {
        expect(labels[key], `${lang}.${key}`).toBeTruthy()
        expect(labels[key], `${lang}.${key}`).not.toBe(DEFAULT_UI_LABELS[key])
      }
    }
  })
})

describe('menu labels', () => {
  it('are the catalogue labels of each language, as the menu test reads them', () => {
    // src-tauri/tests/menu.rs builds the menu from the same file, so the
    // labels, their keys and the app's MenuLabels stay in step.
    for (const lang of LANGUAGES) {
      expect(menuLabels(lang), lang).toEqual(messages[lang].menu)
      expect(menuLabels(lang), lang).toEqual(menuFixture[lang])
    }
    expect(menuLabels('de').quit).toBe('Shotix beenden')
    expect(menuLabels('fr').about).toBe('À propos de Shotix')
  })

  it('the bundle declares the catalogue languages, so macOS panels follow the system', () => {
    const array = infoPlist.match(/<key>CFBundleLocalizations<\/key>\s*<array>([\s\S]*?)<\/array>/)
    expect(array, 'CFBundleLocalizations').not.toBeNull()
    const declared = [...array![1].matchAll(/<string>([^<]+)<\/string>/g)].map((m) => m[1])
    expect(declared).toEqual([...LANGUAGES])
  })
})
