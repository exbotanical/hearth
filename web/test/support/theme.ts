import type { ColorSchemeQuery } from '../../src/lib/theme/appearance'

/** An in-memory `localStorage`. */
export class MemoryStorage implements Pick<
  Storage,
  'getItem' | 'removeItem' | 'setItem'
> {
  private readonly items = new Map<string, string>()

  constructor(items: Record<string, string> = {}) {
    for (const [key, value] of Object.entries(items)) {
      this.items.set(key, value)
    }
  }

  getItem(key: string): null | string {
    return this.items.get(key) ?? null
  }

  setItem(key: string, value: string): void {
    this.items.set(key, value)
  }

  removeItem(key: string): void {
    this.items.delete(key)
  }
}

/** A `(prefers-color-scheme: dark)` media query whose match a test changes. */
export class FakeQuery implements ColorSchemeQuery {
  matches: boolean
  private readonly listeners = new Set<(event: { matches: boolean }) => void>()

  constructor(matches: boolean) {
    this.matches = matches
  }

  addEventListener(
    _type: 'change',
    listener: (event: { matches: boolean }) => void,
  ): void {
    this.listeners.add(listener)
  }

  removeEventListener(
    _type: 'change',
    listener: (event: { matches: boolean }) => void,
  ): void {
    this.listeners.delete(listener)
  }

  set(matches: boolean): void {
    this.matches = matches
    for (const listener of this.listeners) {
      listener({ matches })
    }
  }
}
