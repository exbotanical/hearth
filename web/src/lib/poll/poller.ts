/** The page whose visibility pauses polling, such as `document`. */
export interface VisibilitySource {
  readonly visibilityState: DocumentVisibilityState
  addEventListener: (type: 'visibilitychange', listener: () => void) => void
  removeEventListener: (type: 'visibilitychange', listener: () => void) => void
}

export interface Poller {
  /** Runs at once, then every interval while the page is visible. */
  start: () => void
  /** Runs at once, and restarts the interval. */
  refresh: () => Promise<void>
  stop: () => void
}

/**
 * Runs `run` every `intervalMs` milliseconds after the previous run ends, pauses while `page`
 * is hidden, and runs at once when it becomes visible again. `run` handles its own failures.
 */
export function createPoller(
  run: () => Promise<void>,
  intervalMs: number,
  page: VisibilitySource,
): Poller {
  let timer: ReturnType<typeof setTimeout> | undefined
  let stopped = true

  function cancel(): void {
    clearTimeout(timer)
    timer = undefined
  }

  function schedule(): void {
    cancel()
    if (!stopped && page.visibilityState === 'visible') {
      timer = setTimeout(() => void refresh(), intervalMs)
    }
  }

  async function refresh(): Promise<void> {
    cancel()
    await run()
    schedule()
  }

  function visibilityChanged(): void {
    if (page.visibilityState === 'visible') {
      void refresh()
    } else {
      cancel()
    }
  }

  return {
    start() {
      stopped = false
      page.addEventListener('visibilitychange', visibilityChanged)
      void refresh()
    },
    refresh,
    stop() {
      stopped = true
      page.removeEventListener('visibilitychange', visibilityChanged)
      cancel()
    },
  }
}
