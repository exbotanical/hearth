import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import App from '../src/App.vue'
import { systemDarkPreference } from '../src/lib/theme/appearance'

import { FakeQuery, MemoryStorage } from './support/theme'
import { FakePage, FakeServer, invalid, row } from './support/units'

function mountApp(server: FakeServer) {
  const root = document.createElement('html')
  const wrapper = mount(App, {
    props: {
      fetcher: server.fetch,
      page: new FakePage(),
      preference: systemDarkPreference(() => new FakeQuery(true)),
      storage: new MemoryStorage(),
      root,
    },
  })
  return { wrapper, root }
}

describe('App', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('shows a card per unit and the invalid units', async () => {
    const server = new FakeServer({
      units: [row(), row({ id: 'tick', name: 'Tick', web: false })],
      invalid: [invalid()],
    })
    const { wrapper } = mountApp(server)
    await flushPromises()
    expect({
      cards: wrapper.findAll('article h3').map(name => name.text()),
      invalid: wrapper.findAll('[data-test="invalid-unit"]').length,
      banner: wrapper.find('[data-test="error-banner"]').exists(),
    }).toEqual({ cards: ['Notes', 'Tick'], invalid: 1, banner: false })
  })

  it('says so when no unit opts in', async () => {
    const { wrapper } = mountApp(new FakeServer({ units: [], invalid: [] }))
    await flushPromises()
    expect({
      cards: wrapper.findAll('article').length,
      empty: wrapper.find('.empty').exists(),
      invalid: wrapper.find('[data-test="invalid-units"]').exists(),
    }).toEqual({ cards: 0, empty: true, invalid: false })
  })

  it('shows the banner when the first request fails', async () => {
    const server = new FakeServer()
    server.unreachable = true
    const { wrapper } = mountApp(server)
    await flushPromises()
    expect({
      banner: wrapper.find('[data-test="error-banner"]').exists(),
      cards: wrapper.findAll('article').length,
    }).toEqual({ banner: true, cards: 0 })
  })

  it('toggles a unit from its switch', async () => {
    const server = new FakeServer()
    const { wrapper } = mountApp(server)
    await flushPromises()
    await wrapper.get('[role="switch"]').trigger('click')
    await flushPromises()
    expect(wrapper.get('[role="switch"]').attributes('aria-checked')).toBe('false')
  })

  it('applies the chosen appearance', async () => {
    const { wrapper, root } = mountApp(new FakeServer())
    await flushPromises()
    const system = root.dataset.appearance
    await wrapper.findAll('input[type="radio"]')[1]?.setValue(true)
    expect([system, root.dataset.appearance]).toEqual(['dark', 'light'])
  })
})
