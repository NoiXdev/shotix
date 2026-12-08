import { flushPromises } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'
import { mountI18n } from '../test/fixtures'
import AppHeader from './AppHeader.vue'

describe('AppHeader', () => {
  it('shows the mono mark, the name and the language', async () => {
    const wrapper = mountI18n(AppHeader, { props: { modelValue: 'pl' } })
    await flushPromises()
    expect(wrapper.text()).toContain('Shotix')
    const svg = wrapper.get('svg')
    expect(svg.html()).toContain('currentColor')
    expect(svg.html()).not.toMatch(/#[0-9a-f]{6}/i)
    expect(wrapper.get('[aria-label="Language"]').text()).toContain('Polski')
  })
})
