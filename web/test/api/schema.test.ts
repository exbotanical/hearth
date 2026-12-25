import { describe, expect, it } from 'vitest'

import { isDashboard, isUnitRow } from '../../src/api/schema'
import { invalid, row } from '../support/units'

describe('isUnitRow', () => {
  it.each<[string, unknown, boolean]>([
    ['a running web unit', row(), true],
    [
      'a timer without a PID or port',
      row({ pid: null, port: null, health_path: null }),
      true,
    ],
    ['null', null, false],
    ['an array', [row()], false],
    ['a missing id', { ...row(), id: undefined }, false],
    ['a numeric name', { ...row(), name: 1 }, false],
    ['a string port', { ...row(), port: '8338' }, false],
    ['a negative PID', { ...row(), pid: -1 }, false],
    ['a fractional port', { ...row(), port: 1.5 }, false],
    ['a string for enabled', { ...row(), enabled: 'yes' }, false],
    ['an unknown health', { ...row(), health: 'starting' }, false],
    ['a numeric health path', { ...row(), health_path: 1 }, false],
  ])('%s is %s', (_case, value, expected) => {
    expect(isUnitRow(value)).toBe(expected)
  })
})

describe('isDashboard', () => {
  it.each<[string, unknown, boolean]>([
    ['units and invalid units', { units: [row()], invalid: [invalid()] }, true],
    ['no units', { units: [], invalid: [] }, true],
    ['a missing invalid list', { units: [] }, false],
    ['a unit that is not a row', { units: [{ id: 'a' }], invalid: [] }, false],
    [
      'an invalid unit without a reason',
      { units: [], invalid: [{ unit: 'a', path: '/a' }] },
      false,
    ],
    ['a string', 'units', false],
  ])('%s is %s', (_case, value, expected) => {
    expect(isDashboard(value)).toBe(expected)
  })
})
