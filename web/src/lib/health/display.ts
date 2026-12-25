import type { Health } from '../../api/schema'

/** The colour of a status dot; each names a `--tone-*` token of the theme. */
export type Tone = 'danger' | 'idle' | 'info' | 'ok' | 'warn'

export interface HealthDisplay {
  label: string
  tone: Tone
}

const DISPLAYS: Record<Health, HealthDisplay> = {
  healthy: { label: 'Healthy', tone: 'ok' },
  active: { label: 'Active', tone: 'info' },
  unhealthy: { label: 'Unhealthy', tone: 'warn' },
  inactive: { label: 'Inactive', tone: 'idle' },
  failed: { label: 'Failed', tone: 'danger' },
}

/** Returns the label and the dot colour that show a unit's health. */
export function healthDisplay(health: Health): HealthDisplay {
  return DISPLAYS[health]
}
