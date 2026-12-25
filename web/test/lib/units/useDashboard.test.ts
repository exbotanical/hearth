import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'

import { POLL_INTERVAL_MS, useDashboard } from '../../../src/lib/units/useDashboard'
import { FakePage, FakeServer, Gate, row } from '../../support/units'

function setUp(server = new FakeServer()) {
  const page = new FakePage()
  const scope = effectScope()
  const state = scope.run(() => useDashboard(server.fetch, page))
  if (state === undefined) {
    throw new Error('the scope did not run')
  }
  return { server, page, scope, state }
}

function enabledOf(
  state: ReturnType<typeof setUp>['state'],
  id = 'notes',
): boolean | undefined {
  return state.dashboard.value?.units.find(unit => unit.id === id)?.enabled
}

describe('useDashboard', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('loads the units at once', async () => {
    const { server, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    expect({ dashboard: state.dashboard.value, error: state.error.value }).toEqual({
      dashboard: server.dashboard,
      error: null,
    })
  })

  it('picks up a changed state on the next poll', async () => {
    const { server, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    server.dashboard = { units: [row({ health: 'failed', pid: null })], invalid: [] }
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS)
    expect(state.dashboard.value?.units[0]?.health).toBe('failed')
  })

  it('keeps the last units and reports a failed poll until one succeeds', async () => {
    const { server, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    const loaded = state.dashboard.value
    server.failure = 500
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS)
    const failed = {
      dashboard: state.dashboard.value,
      reported: state.error.value !== null,
    }
    server.failure = null
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS)
    expect([failed, state.error.value]).toEqual([
      { dashboard: loaded, reported: true },
      null,
    ])
  })

  it('does not poll while the page is hidden, and refreshes when it is shown', async () => {
    const { server, page, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    page.set('hidden')
    server.dashboard = { units: [row({ name: 'Renamed' })], invalid: [] }
    await vi.advanceTimersByTimeAsync(3 * POLL_INTERVAL_MS)
    const whileHidden = state.dashboard.value?.units[0]?.name
    page.set('visible')
    await vi.advanceTimersByTimeAsync(0)
    expect([whileHidden, state.dashboard.value?.units[0]?.name]).toEqual([
      'Notes',
      'Renamed',
    ])
  })

  it.each([true, false])('toggling to %s updates the unit', async enabled => {
    const { state } = setUp(
      new FakeServer({ units: [row({ enabled: !enabled })], invalid: [] }),
    )
    await vi.advanceTimersByTimeAsync(0)
    const toggled = state.toggle('notes', enabled)
    const busy = state.pending.value.has('notes')
    await toggled
    expect({
      busy,
      enabled: enabledOf(state),
      pending: state.pending.value.size,
    }).toEqual({
      busy: true,
      enabled,
      pending: 0,
    })
  })

  it('refreshes every unit right after a toggle', async () => {
    const server = new FakeServer({ units: [row(), row({ id: 'tick' })], invalid: [] })
    const { state } = setUp(server)
    await vi.advanceTimersByTimeAsync(0)
    server.dashboard = {
      ...server.dashboard,
      units: server.dashboard.units.map(unit =>
        unit.id === 'tick' ? { ...unit, pid: 7 } : unit,
      ),
    }
    await state.toggle('notes', false)
    expect(state.dashboard.value?.units.find(unit => unit.id === 'tick')?.pid).toBe(7)
  })

  it('keeps the units and reports a toggle that fails', async () => {
    const { server, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    server.failure = 403
    await state.toggle('notes', false)
    expect({ enabled: enabledOf(state), reported: state.error.value !== null }).toEqual({
      enabled: true,
      reported: true,
    })
  })

  it('discards a poll that started before a toggle and answers after it', async () => {
    const { server, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    const gate = new Gate()
    server.hold = gate.promise
    await vi.advanceTimersByTimeAsync(POLL_INTERVAL_MS)
    server.hold = null
    await state.toggle('notes', false)
    gate.open()
    await vi.advanceTimersByTimeAsync(0)
    expect(enabledOf(state)).toBe(false)
  })

  it('stops polling once its scope ends', async () => {
    const { server, scope, state } = setUp()
    await vi.advanceTimersByTimeAsync(0)
    scope.stop()
    server.dashboard = { units: [], invalid: [] }
    await vi.advanceTimersByTimeAsync(3 * POLL_INTERVAL_MS)
    expect(state.dashboard.value?.units).toHaveLength(1)
  })
})
