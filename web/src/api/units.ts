import { isDashboard, isUnitRow } from './schema'

import type { Dashboard, UnitRow } from './schema'

/** The subset of `fetch` that the client calls. */
export type Fetch = (input: string, init?: RequestInit) => Promise<Response>

/** A request to the API that failed, answered an error status, or answered an unexpected body. */
export class ApiError extends Error {
  override name = 'ApiError'
}

const ACCEPT_JSON = { Accept: 'application/json' }

/** Fetches every unit with its state and health, and every invalid unit. */
export async function fetchDashboard(fetcher: Fetch): Promise<Dashboard> {
  const body = await requestJson(fetcher, 'GET', '/api/units', { headers: ACCEPT_JSON })
  if (!isDashboard(body)) {
    throw new ApiError('GET /api/units answered an unexpected body')
  }
  return body
}

/** Sets `Enabled=` of the unit `id`, and returns the unit as the server lists it afterwards. */
export async function setEnabled(
  fetcher: Fetch,
  id: string,
  enabled: boolean,
): Promise<UnitRow> {
  const path = `/api/units/${encodeURIComponent(id)}/enabled`
  const body = await requestJson(fetcher, 'POST', path, {
    headers: { ...ACCEPT_JSON, 'Content-Type': 'application/json' },
    body: JSON.stringify({ enabled }),
  })
  if (!isUnitRow(body)) {
    throw new ApiError(`POST ${path} answered an unexpected body`)
  }
  return body
}

async function requestJson(
  fetcher: Fetch,
  method: string,
  path: string,
  init: RequestInit,
): Promise<unknown> {
  const response = await send(fetcher, method, path, init)
  if (!response.ok) {
    throw new ApiError(`${method} ${path} answered ${response.status}`)
  }
  try {
    const body: unknown = await response.json()
    return body
  } catch (error) {
    throw new ApiError(`${method} ${path} answered a body that is not JSON`, {
      cause: error,
    })
  }
}

async function send(
  fetcher: Fetch,
  method: string,
  path: string,
  init: RequestInit,
): Promise<Response> {
  try {
    return await fetcher(path, { ...init, method })
  } catch (error) {
    throw new ApiError(`${method} ${path} did not reach hearth`, { cause: error })
  }
}
