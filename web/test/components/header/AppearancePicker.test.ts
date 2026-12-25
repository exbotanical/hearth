import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import AppearancePicker from '../../../src/components/header/AppearancePicker.vue'

import type { Appearance } from '../../../src/lib/theme/appearance'

describe('AppearancePicker', () => {
  it.each<[Appearance, number]>([
    ['system', 0],
    ['light', 1],
    ['dark', 2],
  ])('checks the option of %s', (modelValue, index) => {
    const wrapper = mount(AppearancePicker, { props: { modelValue } })
    const checked = wrapper.findAll('input').map(input => input.element.checked)
    expect(checked.indexOf(true)).toBe(index)
  })

  it('reports the option that is chosen', async () => {
    const wrapper = mount(AppearancePicker, { props: { modelValue: 'system' } })
    await wrapper.findAll('input')[2]?.setValue(true)
    expect(wrapper.emitted('update:modelValue')).toEqual([['dark']])
  })
})
