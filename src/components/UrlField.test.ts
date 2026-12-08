import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '../lib/api'
import { mountI18n } from '../test/fixtures'
import UrlField from './UrlField.vue'

vi.mock('../lib/api')

beforeEach(() => vi.resetAllMocks())

describe('UrlField', () => {
  it('load list appends the lines of the picked file', async () => {
    vi.mocked(api.pickUrlList).mockResolvedValue('https://b.test/\nhttps://c.test/\n')
    const wrapper = mountI18n(UrlField, { props: { modelValue: 'https://a.test/\n' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toEqual([
      ['https://a.test/\nhttps://b.test/\nhttps://c.test/'],
    ])
  })

  it('a cancelled pick changes nothing', async () => {
    vi.mocked(api.pickUrlList).mockResolvedValue(null)
    const wrapper = mountI18n(UrlField, { props: { modelValue: '' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
  })

  it('shows why a list could not be read', async () => {
    vi.mocked(api.pickUrlList).mockRejectedValue('cannot read the file: denied')
    const wrapper = mountI18n(UrlField, { props: { modelValue: '' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="alert"]').text()).toBe('cannot read the file: denied')
  })
})
