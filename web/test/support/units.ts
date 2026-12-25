import type { Dashboard, InvalidUnit, UnitRow } from '../../src/api/schema'
import type { Fetch } from '../../src/api/units'
import type { VisibilitySource } from '../../src/lib/poll/poller'

export function row(fields: Partial<UnitRow> = {}): UnitRow {
  return {
    id: 'notes',
    name: 'Notes',
    systemd_name: 'notes.service',
    path: '/home/u/.config/systemd/user/notes.service',
    web: true,
    port: 8338,
    health_path: '/health',
    enabled: true,
    active_state: 'active',
    sub_state: 'running',
    pid: 42,
    health: 'healthy',
    ...fields,
  }
}

export function invalid(fields: Partial<InvalidUnit> = {}): InvalidUnit {
  return {
    unit: 'bad.service',
    path: '/home/u/.config/systemd/user/bad.service',
    reason: 'Web=yes requires a PORT= in Environment=',
    ...fields,
  }
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

const TOGGLE = /^\/api\/units\/([^/]+)\/enabled$/

/** An in-memory hearth that answers the two API routes as the Rust server does. */
export class FakeServer {
  dashboard: Dashboard
  /** The status that every request answers while set. */
  failure: null | number = null
  /** Whether requests fail before they reach the server. */
  unreachable = false
  /** While set, a GET answers the units as they were when it arrived, once the promise resolves. */
  hold: null | Promise<void> = null

  constructor(dashboard?: Dashboard) {
    this.dashboard = dashboard ?? { units: [row()], invalid: [] }
  }

  fetch: Fetch = async (input, init) => {
    if (this.unreachable) {
      throw new TypeError('Failed to fetch')
    }
    if (this.failure !== null) {
      return new Response('failure', { status: this.failure })
    }
    const method = init?.method ?? 'GET'
    if (method === 'GET' && input === '/api/units') {
      const snapshot = this.dashboard
      await this.hold
      return json(snapshot)
    }
    const id = TOGGLE.exec(input)?.[1]
    return method === 'POST' && id !== undefined
      ? this.toggle(decodeURIComponent(id), init)
      : new Response('', { status: 404 })
  }

  private toggle(id: string, init: RequestInit | undefined): Response {
    const headers = new Headers(init?.headers)
    if (headers.get('Content-Type') !== 'application/json') {
      return new Response('', { status: 415 })
    }
    const body: unknown = typeof init?.body === 'string' ? JSON.parse(init.body) : null
    if (
      typeof body !== 'object' ||
      body === null ||
      !('enabled' in body) ||
      typeof body.enabled !== 'boolean'
    ) {
      return new Response('', { status: 422 })
    }
    const unit = this.dashboard.units.find(other => other.id === id)
    if (unit === undefined) {
      return new Response('', { status: 404 })
    }
    const updated = { ...unit, enabled: body.enabled }
    this.dashboard = {
      ...this.dashboard,
      units: this.dashboard.units.map(other => (other.id === id ? updated : other)),
    }
    return json(updated)
  }
}

/** A page whose visibility a test sets. */
export class FakePage implements VisibilitySource {
  visibilityState: DocumentVisibilityState = 'visible'
  private readonly listeners = new Set<() => void>()

  addEventListener(_type: 'visibilitychange', listener: () => void): void {
    this.listeners.add(listener)
  }

  removeEventListener(_type: 'visibilitychange', listener: () => void): void {
    this.listeners.delete(listener)
  }

  set(state: DocumentVisibilityState): void {
    this.visibilityState = state
    for (const listener of this.listeners) {
      listener()
    }
  }
}

/** A promise that a test resolves. */
export class Gate {
  readonly promise: Promise<void>
  private release?: () => void

  constructor() {
    this.promise = new Promise(resolve => {
      this.release = resolve
    })
  }

  open(): void {
    this.release?.()
  }
}
