import { describe, expect, it } from 'vitest'
import { mountI18n } from '../test/fixtures'
import ThemeChoice from './ThemeChoice.vue'

describe('ThemeChoice', () => {
  it('ThemeChoice both maps to two themes', async () => {
    const wrapper = mountI18n(ThemeChoice, { props: { modelValue: ['light'] } })
    expect(wrapper.get('[role="radio"][aria-checked="true"]').text()).toBe('Light')

    await wrapper.get('[data-testid="theme-both"]').trigger('click')
    expect(wrapper.emitted('update:modelValue')).toEqual([[['light', 'dark']]])

    await wrapper.setProps({ modelValue: ['dark', 'light'] })
    expect(wrapper.get('[role="radio"][aria-checked="true"]').text()).toBe('Both')

    await wrapper.get('[data-testid="theme-dark"]').trigger('click')
    expect(wrapper.emitted('update:modelValue')!.at(-1)).toEqual([['dark']])
  })

  it('no theme selects no option', () => {
    const wrapper = mountI18n(ThemeChoice, { props: { modelValue: [] } })
    expect(wrapper.find('[role="radio"][aria-checked="true"]').exists()).toBe(false)
  })
})
