// Fixtures for component tests: a small library, a mount helper with i18n,
// shots and stand-ins for animation frames and engine events. Tests that use
// `captureEngineEvents` mock `../lib/api`.

import { mount, type ComponentMountingOptions } from '@vue/test-utils'
import { vi } from 'vitest'
import type { Component } from 'vue'
import { i18n } from '../i18n'
import * as api from '../lib/api'
import type { EngineEvent, Library, Settings, ShotInfo, Summary } from '../lib/types'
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
    subfolder: false,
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
    alwaysOnTop: false,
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

/** A shot of `https://example.com/` at 1520 × 949, light, with `done` of `total` done. */
export function testShot(done: number, total = 4, over: Partial<ShotInfo> = {}): ShotInfo {
  return {
    url: 'https://example.com/',
    width: 1520,
    height: 949,
    theme: 'light',
    file: `/pics/Shotix/shot-${done}.png`,
    done,
    total,
    ...over,
  }
}

export function testSummary(over: Partial<Summary> = {}): Summary {
  return { total: 4, done: 4, failed: 0, out: '/pics/Shotix', aborted: false, ...over }
}

/**
 * Replaces `requestAnimationFrame` until `vi.unstubAllGlobals()`; frames run
 * only when the returned function is called.
 */
export function stubAnimationFrames(): () => void {
  const frames = new Map<number, FrameRequestCallback>()
  let next = 1
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    frames.set(next, cb)
    return next++
  })
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id))
  return () => {
    const callbacks = [...frames.values()]
    frames.clear()
    for (const cb of callbacks) cb(0)
  }
}

/**
 * Makes the mocked `api.onEngineEvent` hand its callback over; the returned
 * function sends an engine event to the latest listener.
 */
export function captureEngineEvents(): (event: EngineEvent) => void {
  let listener: ((event: EngineEvent) => void) | undefined
  vi.mocked(api.onEngineEvent).mockImplementation(async (cb) => {
    listener = cb
    return () => {}
  })
  return (event) => listener!(event)
}
