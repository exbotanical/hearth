import { describe, expect, it } from 'vitest'

import { ApiError, fetchDashboard, setEnabled } from '../../src/api/units'
import { FakeServer, invalid, row } from '../support/units'

import type { Fetch } from '../../src/api/units'

const notJson: Fetch = async () => new Response('<html>', { status: 200 })
const unexpected: Fetch = async () => Response.json({ units: 'none' })

describe('fetchDashboard', () => {
  it('returns the units and the invalid units', async () => {
    const dashboard = {
      units: [row(), row({ id: 'tick', web: false })],
      invalid: [invalid()],
    }
    await expect(fetchDashboard(new FakeServer(dashboard).fetch)).resolves.toEqual(
      dashboard,
    )
  })

  it.each<[string, () => Fetch]>([
    [
      'an error status',
      () => {
        const server = new FakeServer()
        server.failure = 500
        return server.fetch
      },
    ],
    [
      'a network failure',
      () => {
        const server = new FakeServer()
        server.unreachable = true
        return server.fetch
      },
    ],
    ['a body that is not JSON', () => notJson],
    ['a body that is not a dashboard', () => unexpected],
  ])('rejects %s', async (_case, fetcher) => {
    await expect(fetchDashboard(fetcher())).rejects.toBeInstanceOf(ApiError)
  })
})

describe('setEnabled', () => {
  it.each([true, false])('returns the unit with enabled %s', async enabled => {
    const server = new FakeServer({ units: [row({ enabled: !enabled })], invalid: [] })
    await expect(setEnabled(server.fetch, 'notes', enabled)).resolves.toEqual(
      row({ enabled }),
    )
  })

  it('reaches the unit whose id needs encoding', async () => {
    const server = new FakeServer({ units: [row({ id: 'a/b' })], invalid: [] })
    await expect(setEnabled(server.fetch, 'a/b', false)).resolves.toEqual(
      row({ id: 'a/b', enabled: false }),
    )
  })

  it.each<[string, () => Fetch]>([
    ['an unknown unit', () => new FakeServer({ units: [], invalid: [] }).fetch],
    [
      'a forbidden request',
      () => {
        const server = new FakeServer()
        server.failure = 403
        return server.fetch
      },
    ],
    ['a body that is not a unit', () => unexpected],
  ])('rejects %s', async (_case, fetcher) => {
    await expect(setEnabled(fetcher(), 'notes', true)).rejects.toBeInstanceOf(ApiError)
  })
})
