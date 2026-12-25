import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import EnabledSwitch from '../../../src/components/units/EnabledSwitch.vue'

describe('EnabledSwitch', () => {
  it.each([
    [true, 'true'],
    [false, 'false'],
  ])('checked %s is a switch with aria-checked %s', (checked, ariaChecked) => {
    const wrapper = mount(EnabledSwitch, {
      props: { checked, label: 'Notes enabled', busy: false },
    })
    const button = wrapper.get('button')
    expect({
      role: button.attributes('role'),
      checked: button.attributes('aria-checked'),
      name: button.attributes('aria-label'),
    }).toEqual({ role: 'switch', checked: ariaChecked, name: 'Notes enabled' })
  })

  it.each([
    [true, false, [[false]]],
    [false, false, [[true]]],
    [true, true, undefined],
  ])('checked %s and busy %s asks for %o on a click', async (checked, busy, expected) => {
    const wrapper = mount(EnabledSwitch, {
      props: { checked, label: 'Notes enabled', busy },
    })
    await wrapper.get('button').trigger('click')
    expect(wrapper.emitted('change')).toEqual(expected)
  })
})
