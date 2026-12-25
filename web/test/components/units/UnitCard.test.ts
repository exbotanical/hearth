import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import UnitCard from '../../../src/components/units/UnitCard.vue'
import { row } from '../../support/units'

import type { UnitRow } from '../../../src/api/schema'

function card(unit: UnitRow) {
  return mount(UnitCard, { props: { unit, busy: false } })
}

describe('UnitCard', () => {
  it('shows the unit', () => {
    const wrapper = card(row())
    const path = wrapper.get('[data-test="path"]')
    expect({
      name: wrapper.get('h3').text(),
      health: wrapper.get('[data-test="health"]').text(),
      pid: wrapper.get('[data-test="pid"]').text(),
      port: wrapper.get('[data-test="port"]').text(),
      path: path.text(),
      title: path.attributes('title'),
      open: wrapper.get('a').attributes('href'),
    }).toEqual({
      name: 'Notes',
      health: 'Healthy',
      pid: '42',
      port: '8338',
      path: '/home/u/.config/systemd/user/notes.service',
      title: '/home/u/.config/systemd/user/notes.service',
      open: '/notes/',
    })
  })

  it('shows a dash for a missing PID and port, and no Open link without a web interface', () => {
    const wrapper = card(row({ web: false, pid: null, port: null, health: 'inactive' }))
    expect({
      pid: wrapper.get('[data-test="pid"]').text(),
      port: wrapper.get('[data-test="port"]').text(),
      links: wrapper.findAll('a').length,
    }).toEqual({ pid: '–', port: '–', links: 0 })
  })

  it('asks to toggle the unit to the opposite setting', async () => {
    const wrapper = card(row({ enabled: false }))
    await wrapper.get('[role="switch"]').trigger('click')
    expect(wrapper.emitted('toggle')).toEqual([[true]])
  })
})
