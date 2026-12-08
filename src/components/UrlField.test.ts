import { flushPromises } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import * as api from '../lib/api'
import { mountI18n } from '../test/fixtures'
import UrlField from './UrlField.vue'

vi.mock('../lib/api')

beforeEach(() => vi.resetAllMocks())

describe('UrlField', () => {
  it('load list appends the entries of the picked file', async () => {
    // The backend reads the file as the CLI does: comments and blank lines are gone.
    vi.mocked(api.pickUrlList).mockResolvedValue(['https://b.test/', 'c.test/x'])
    const wrapper = mountI18n(UrlField, { props: { modelValue: 'https://a.test/\n' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    // The file dialog's filter is named in the UI language.
    expect(api.pickUrlList).toHaveBeenCalledWith('Text files')
    expect(wrapper.emitted('update:modelValue')).toEqual([
      ['https://a.test/\nhttps://b.test/\nc.test/x'],
    ])
  })

  it('load list fills an empty field', async () => {
    vi.mocked(api.pickUrlList).mockResolvedValue(['https://b.test/'])
    const wrapper = mountI18n(UrlField, { props: { modelValue: '  ' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toEqual([['https://b.test/']])
  })

  it('a list without entries changes nothing', async () => {
    vi.mocked(api.pickUrlList).mockResolvedValue([])
    const wrapper = mountI18n(UrlField, { props: { modelValue: 'https://a.test/' } })
    await wrapper.get('button').trigger('click')
    await flushPromises()
    expect(wrapper.emitted('update:modelValue')).toBeUndefined()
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
    expect(wrapper.get('[role="alert"]').text()).toBe(
      'The list could not be loaded: cannot read the file: denied',
    )
  })
})
