import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { createPoller } from '../../../src/lib/poll/poller'
import { FakePage } from '../../support/units'

const INTERVAL = 5000

function counting(): { runs: () => number; run: () => Promise<void> } {
  let runs = 0
  return {
    runs: () => runs,
    run: async () => {
      runs++
    },
  }
}

describe('createPoller', () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it.each([
    [0, 1],
    [INTERVAL - 1, 1],
    [INTERVAL, 2],
    [3 * INTERVAL, 4],
  ])('after %i ms has run %i times', async (elapsed, expected) => {
    const counter = counting()
    createPoller(counter.run, INTERVAL, new FakePage()).start()
    await vi.advanceTimersByTimeAsync(elapsed)
    expect(counter.runs()).toBe(expected)
  })

  it('does not run while the page is hidden, and runs at once when it is shown', async () => {
    const counter = counting()
    const page = new FakePage()
    createPoller(counter.run, INTERVAL, page).start()
    await vi.advanceTimersByTimeAsync(0)
    page.set('hidden')
    await vi.advanceTimersByTimeAsync(4 * INTERVAL)
    const whileHidden = counter.runs()
    page.set('visible')
    await vi.advanceTimersByTimeAsync(0)
    const onShow = counter.runs()
    await vi.advanceTimersByTimeAsync(INTERVAL)
    expect([whileHidden, onShow, counter.runs()]).toEqual([1, 2, 3])
  })

  it('restarts the interval on a refresh', async () => {
    const counter = counting()
    const poller = createPoller(counter.run, INTERVAL, new FakePage())
    poller.start()
    await vi.advanceTimersByTimeAsync(INTERVAL - 1000)
    await poller.refresh()
    await vi.advanceTimersByTimeAsync(INTERVAL - 1)
    const beforeInterval = counter.runs()
    await vi.advanceTimersByTimeAsync(1)
    expect([beforeInterval, counter.runs()]).toEqual([2, 3])
  })

  it('stops running once stopped, even when the page is shown again', async () => {
    const counter = counting()
    const page = new FakePage()
    const poller = createPoller(counter.run, INTERVAL, page)
    poller.start()
    await vi.advanceTimersByTimeAsync(0)
    poller.stop()
    page.set('hidden')
    page.set('visible')
    await vi.advanceTimersByTimeAsync(3 * INTERVAL)
    expect(counter.runs()).toBe(1)
  })
})
