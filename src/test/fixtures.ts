// Fixtures for component tests: a small library and a mount helper with i18n.

import { mount, type ComponentMountingOptions } from '@vue/test-utils'
import type { Component } from 'vue'
import { i18n } from '../i18n'
import type { Library, Settings } from '../lib/types'
import { useLibrary } from '../lib/useLibrary'

export function testSettings(over: Partial<Settings> = {}): Settings {
  return {
    sizes: ['1520x949', '390x774'],
    themes: ['light', 'dark'],
    dpr: 1,
    mobile: true,
    hide: [],
    cookies: [],
    storageThemeKey: null,
    wait: 0,
    timeout: 60000,
    out: '/pics/Shotix',
    ...over,
  }
}

/**
 * Two presets, two collections (`c1` links `p1`, `c2` has own settings), three
 * size chips; `c1` is selected and unmodified.
 */
export function testLibrary(): Library {
  const urls = ['https://example.com/', 'https://example.com/about/']
  return {
    schema: 1,
    presets: [
      { id: 'p1', name: 'Standard', settings: testSettings() },
      { id: 'p2', name: 'Team sites', settings: testSettings({ dpr: 2, sizes: ['1920x1080'] }) },
    ],
    collections: [
      { id: 'c1', name: 'Relaunch', urls, settings: null, presetId: 'p1' },
      {
        id: 'c2',
        name: 'Shop',
        urls: ['https://example.com/shop/'],
        settings: testSettings({ themes: ['light'] }),
        presetId: null,
      },
    ],
    sizeChips: ['1520x949', '390x774', '1920x1080'],
    working: {
      collectionId: 'c1',
      presetId: 'p1',
      urls: urls.join('\n'),
      settings: testSettings(),
    },
    language: null,
    updateCheck: true,
    dismissedUpdate: null,
    browser: { mode: 'builtin' },
  }
}

/** Puts a fresh test library into the shared library state and returns it (reactive). */
export function useTestLibrary(lib: Library = testLibrary()): Library {
  const state = useLibrary()
  state.lib.value = lib
  return state.lib.value!
}

/** Mounts with the app's i18n (English unless the test switches it). */
export function mountI18n<C extends Component>(
  component: C,
  options: ComponentMountingOptions<C> = {} as ComponentMountingOptions<C>,
) {
  return mount(component, {
    ...options,
    global: { ...options.global, plugins: [...(options.global?.plugins ?? []), i18n] },
  } as ComponentMountingOptions<C>)
}
