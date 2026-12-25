import { describe, expect, it } from 'vitest'

import { HEALTHS } from '../../../src/api/schema'
import { healthDisplay } from '../../../src/lib/health/display'

import type { Health } from '../../../src/api/schema'
import type { HealthDisplay } from '../../../src/lib/health/display'

describe('healthDisplay', () => {
  it.each<[Health, HealthDisplay]>([
    ['healthy', { label: 'Healthy', tone: 'ok' }],
    ['active', { label: 'Active', tone: 'info' }],
    ['unhealthy', { label: 'Unhealthy', tone: 'warn' }],
    ['inactive', { label: 'Inactive', tone: 'idle' }],
    ['failed', { label: 'Failed', tone: 'danger' }],
  ])('shows %s as %o', (health, display) => {
    expect(healthDisplay(health)).toEqual(display)
  })

  it('gives every health its own colour and label', () => {
    const displays = HEALTHS.map(health => healthDisplay(health))
    expect({
      tones: new Set(displays.map(display => display.tone)).size,
      labels: new Set(displays.map(display => display.label)).size,
    }).toEqual({ tones: HEALTHS.length, labels: HEALTHS.length })
  })
})
