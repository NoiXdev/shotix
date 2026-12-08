import { afterEach, describe, expect, it, vi } from 'vitest'
import { i18n } from '../i18n'
import { mountI18n, useTestLibrary } from '../test/fixtures'
import SizeChips from './SizeChips.vue'

vi.mock('../lib/api')

function chips(wrapper: ReturnType<typeof mountI18n>) {
  return wrapper.findAll('[aria-pressed]').map((b) => [b.text(), b.attributes('aria-pressed')])
}

describe('SizeChips', () => {
  it('SizeChips add, toggle, remove', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(SizeChips)
    expect(chips(wrapper)).toEqual([
      ['1520 × 949', 'true'],
      ['390 × 774', 'true'],
      ['1920 × 1080', 'false'],
    ])

    // Toggle
    await wrapper.findAll('[aria-pressed]')[2].trigger('click')
    expect(lib.working.settings.sizes).toEqual(['1520x949', '390x774', '1920x1080'])
    await wrapper.findAll('[aria-pressed]')[0].trigger('click')
    expect(lib.working.settings.sizes).toEqual(['390x774', '1920x1080'])

    // Remove
    await wrapper.get('[aria-label="Remove 390 × 774"]').trigger('click')
    expect(lib.sizeChips).toEqual(['1520x949', '1920x1080'])
    expect(lib.working.settings.sizes).toEqual(['1920x1080'])

    // Add: Enter commits a valid size and selects it
    await wrapper.get('[data-testid="size-custom"]').trigger('click')
    const input = wrapper.get('input')
    await input.setValue('1280 × 800')
    await input.trigger('keydown', { key: 'Enter' })
    expect(lib.sizeChips).toEqual(['1520x949', '1920x1080', '1280x800'])
    expect(lib.working.settings.sizes).toEqual(['1920x1080', '1280x800'])
    expect(wrapper.find('input').exists()).toBe(false)
  })

  it('an invalid custom size adds no chip; Esc cancels', async () => {
    const lib = useTestLibrary()
    const wrapper = mountI18n(SizeChips)
    await wrapper.get('[data-testid="size-custom"]').trigger('click')
    const input = wrapper.get('input')
    await input.setValue('12x')
    await input.trigger('keydown', { key: 'Enter' })
    expect(lib.sizeChips).toEqual(['1520x949', '390x774', '1920x1080'])
    expect(input.attributes('aria-invalid')).toBe('true')

    await input.trigger('keydown', { key: 'Escape' })
    expect(wrapper.find('input').exists()).toBe(false)
    expect(lib.sizeChips).toEqual(['1520x949', '390x774', '1920x1080'])
  })

  it('selected sizes missing from the chip list show as selected chips', () => {
    const lib = useTestLibrary()
    lib.working.settings.sizes = ['1366x768']
    const wrapper = mountI18n(SizeChips)
    expect(chips(wrapper)).toEqual([
      ['1520 × 949', 'false'],
      ['390 × 774', 'false'],
      ['1920 × 1080', 'false'],
      ['1366 × 768', 'true'],
    ])
  })

  it('the remove label is localised as a whole', async () => {
    useTestLibrary()
    i18n.global.locale.value = 'de'
    const wrapper = mountI18n(SizeChips)
    expect(wrapper.find('[aria-label="390 × 774 entfernen"]').exists()).toBe(true)
  })
})

afterEach(() => {
  i18n.global.locale.value = 'en'
})
