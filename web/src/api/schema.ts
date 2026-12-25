/** The health of a unit, from its state and, when it has a `Health=` path, a check of it. */
export type Health = 'active' | 'failed' | 'healthy' | 'inactive' | 'unhealthy'

export const HEALTHS: readonly Health[] = [
  'healthy',
  'active',
  'unhealthy',
  'inactive',
  'failed',
]

/** A valid unit with its state and health, as `GET /api/units` lists it. */
export interface UnitRow {
  id: string
  name: string
  systemd_name: string
  path: string
  web: boolean
  port: null | number
  health_path: null | string
  enabled: boolean
  active_state: string
  sub_state: string
  pid: null | number
  health: Health
}

/** A unit file whose `[X-Hearth]` section is invalid, and the reason. */
export interface InvalidUnit {
  unit: string
  path: string
  reason: string
}

export interface Dashboard {
  units: UnitRow[]
  invalid: InvalidUnit[]
}

type Fields = Partial<Record<string, unknown>>

function isFields(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isString(value: unknown): value is string {
  return typeof value === 'string'
}

function isBoolean(value: unknown): value is boolean {
  return typeof value === 'boolean'
}

function isOptionalCount(value: unknown): value is null | number {
  return (
    value === null || (typeof value === 'number' && Number.isInteger(value) && value >= 0)
  )
}

function isOptionalString(value: unknown): value is null | string {
  return value === null || isString(value)
}

export function isHealth(value: unknown): value is Health {
  return HEALTHS.some(health => health === value)
}

export function isUnitRow(value: unknown): value is UnitRow {
  return (
    isFields(value) &&
    isString(value.id) &&
    isString(value.name) &&
    isString(value.systemd_name) &&
    isString(value.path) &&
    isBoolean(value.web) &&
    isOptionalCount(value.port) &&
    isOptionalString(value.health_path) &&
    isBoolean(value.enabled) &&
    isString(value.active_state) &&
    isString(value.sub_state) &&
    isOptionalCount(value.pid) &&
    isHealth(value.health)
  )
}

export function isInvalidUnit(value: unknown): value is InvalidUnit {
  return (
    isFields(value) &&
    isString(value.unit) &&
    isString(value.path) &&
    isString(value.reason)
  )
}

export function isDashboard(value: unknown): value is Dashboard {
  return (
    isFields(value) &&
    Array.isArray(value.units) &&
    value.units.every(isUnitRow) &&
    Array.isArray(value.invalid) &&
    value.invalid.every(isInvalidUnit)
  )
}
