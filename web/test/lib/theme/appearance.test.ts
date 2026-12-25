import { describe, expect, it } from 'vitest'

import {
  APPEARANCE_KEY,
  resolveScheme,
  storeAppearance,
  storedAppearance,
  systemDarkPreference,
} from '../../../src/lib/theme/appearance'
import { FakeQuery, MemoryStorage } from '../../support/theme'

import type { Appearance, ColorScheme } from '../../../src/lib/theme/appearance'

describe('resolveScheme', () => {
  it.each<[Appearance, boolean, ColorScheme]>([
    ['system', true, 'dark'],
    ['system', false, 'light'],
    ['light', true, 'light'],
    ['dark', false, 'dark'],
  ])('%s with a dark preference %s gives %s', (appearance, dark, scheme) => {
    expect(resolveScheme(appearance, dark)).toBe(scheme)
  })
})

describe('storedAppearance', () => {
  it.each<[Record<string, string>, Appearance]>([
    [{}, 'system'],
    [{ [APPEARANCE_KEY]: 'sepia' }, 'system'],
    [{ [APPEARANCE_KEY]: 'dark' }, 'dark'],
    [{ [APPEARANCE_KEY]: 'light' }, 'light'],
  ])('reads %o as %s', (items, appearance) => {
    expect(storedAppearance(new MemoryStorage(items))).toBe(appearance)
  })
})

describe('storeAppearance', () => {
  it.each<[Appearance, null | string]>([
    ['dark', 'dark'],
    ['light', 'light'],
    ['system', null],
  ])('stores %s as %s', (appearance, stored) => {
    const storage = new MemoryStorage({ [APPEARANCE_KEY]: 'dark' })
    storeAppearance(storage, appearance)
    expect(storage.getItem(APPEARANCE_KEY)).toBe(stored)
  })
})

describe('systemDarkPreference', () => {
  it('reads the media query and its changes until unwatched', () => {
    const query = new FakeQuery(true)
    const preference = systemDarkPreference(() => query)
    const seen: boolean[] = []
    const unwatch = preference.watch(dark => seen.push(dark))
    query.set(false)
    unwatch()
    query.set(true)
    expect({ dark: preference.dark, seen }).toEqual({ dark: true, seen: [false] })
  })
})
