import { test as base } from '@playwright/test'

import { invalid, units } from './data'

import type { UnitRow } from '../src/api/schema'
import type { Page, Route } from '@playwright/test'

/** A toggle request that the page sent. */
export interface ToggleRequest {
  id: string
  contentType: null | string
  body: unknown
}

/** The API of hearth, answered in the page through `page.route`. */
export class FakeApi {
  units: UnitRow[] = units()
  invalid = invalid()
  /** The status that every request answers while set. */
  failure: null | number = null
  readonly toggles: ToggleRequest[] = []

  async install(page: Page): Promise<void> {
    await page.route('**/api/units', async route => this.list(route))
    await page.route('**/api/units/*/enabled', async route => this.toggle(route))
  }

  /** Replaces the fields of the unit `id`. */
  change(id: string, fields: Partial<UnitRow>): void {
    this.units = this.units.map(unit => (unit.id === id ? { ...unit, ...fields } : unit))
  }

  private async list(route: Route): Promise<void> {
    if (this.failure !== null) {
      await route.fulfill({ status: this.failure })
      return
    }
    await route.fulfill({ json: { units: this.units, invalid: this.invalid } })
  }

  private async toggle(route: Route): Promise<void> {
    const request = route.request()
    const id = new URL(request.url()).pathname.split('/')[3] ?? ''
    const body: unknown = request.postDataJSON()
    this.toggles.push({
      id,
      contentType: request.headers()['content-type'] ?? null,
      body,
    })
    const enabled =
      typeof body === 'object' && body !== null && 'enabled' in body ? body.enabled : null
    if (this.failure !== null || typeof enabled !== 'boolean') {
      await route.fulfill({ status: this.failure ?? 422 })
      return
    }
    this.change(
      id,
      enabled
        ? { enabled, health: 'healthy', pid: 99 }
        : { enabled, health: 'inactive', pid: null },
    )
    await route.fulfill({ json: this.units.find(unit => unit.id === id) })
  }
}

export const test = base.extend<{ api: FakeApi }>({
  // Every page answers the API from the fake, whether or not a test reads it.
  api: [
    async ({ page }, use) => {
      const api = new FakeApi()
      await api.install(page)
      await use(api)
    },
    { auto: true },
  ],
})

export { expect } from '@playwright/test'
