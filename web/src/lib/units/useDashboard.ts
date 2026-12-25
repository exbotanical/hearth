import type { Ref } from 'vue'

import { onScopeDispose, ref } from 'vue'

import { fetchDashboard, setEnabled } from '../../api/units'
import { createPoller } from '../poll/poller'

import type { Dashboard, UnitRow } from '../../api/schema'
import type { Fetch } from '../../api/units'
import type { VisibilitySource } from '../poll/poller'

/** How often the dashboard asks for the units while the page is visible. */
export const POLL_INTERVAL_MS = 5000

export interface DashboardState {
  /** The latest units, kept when a later request fails; null until the first one succeeds. */
  dashboard: Readonly<Ref<Dashboard | null>>
  /** What the latest request that failed reported, until a request succeeds. */
  error: Readonly<Ref<null | string>>
  /** The ids of the units whose toggle is in flight. */
  pending: Readonly<Ref<ReadonlySet<string>>>
  toggle: (id: string, enabled: boolean) => Promise<void>
}

/** Polls the units while `page` is visible, and toggles them. */
export function useDashboard(
  fetcher: Fetch,
  page: VisibilitySource,
  intervalMs = POLL_INTERVAL_MS,
): DashboardState {
  const dashboard = ref<Dashboard | null>(null)
  const error = ref<null | string>(null)
  const pending = ref<ReadonlySet<string>>(new Set())
  // Each load takes the next number, so a response to an older load that arrives later is discarded.
  let latest = 0

  async function load(): Promise<void> {
    const request = ++latest
    try {
      const next = await fetchDashboard(fetcher)
      if (request === latest) {
        dashboard.value = next
        error.value = null
      }
    } catch (error_) {
      if (request === latest) {
        error.value = describe(error_)
      }
    }
  }

  const poller = createPoller(load, intervalMs, page)

  async function toggle(id: string, enabled: boolean): Promise<void> {
    pending.value = new Set([...pending.value, id])
    try {
      const row = await setEnabled(fetcher, id, enabled)
      dashboard.value = replaceRow(dashboard.value, row)
      error.value = null
    } catch (error_) {
      error.value = describe(error_)
    } finally {
      pending.value = new Set([...pending.value].filter(other => other !== id))
    }
    await poller.refresh()
  }

  poller.start()
  onScopeDispose(poller.stop)
  return { dashboard, error, pending, toggle }
}

function replaceRow(dashboard: Dashboard | null, row: UnitRow): Dashboard | null {
  if (dashboard === null) {
    return null
  }
  return {
    ...dashboard,
    units: dashboard.units.map(unit => (unit.id === row.id ? row : unit)),
  }
}

function describe(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}
