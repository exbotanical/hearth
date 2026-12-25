import { describe, expect, it } from 'vitest'
import { effectScope, nextTick } from 'vue'

import { APPEARANCE_KEY, systemDarkPreference } from '../../../src/lib/theme/appearance'
import { useAppearance } from '../../../src/lib/theme/useAppearance'
import { FakeQuery, MemoryStorage } from '../../support/theme'

import type { Appearance } from '../../../src/lib/theme/appearance'

function setUp(stored: Record<string, string>, dark: boolean) {
  const query = new FakeQuery(dark)
  const storage = new MemoryStorage(stored)
  const root = document.createElement('html')
  const scope = effectScope()
  const theme = scope.run(() =>
    useAppearance(
      systemDarkPreference(() => query),
      storage,
      root,
    ),
  )
  if (theme === undefined) {
    throw new Error('the scope did not run')
  }
  return { query, storage, root, scope, theme }
}

describe('useAppearance', () => {
  it.each<[Record<string, string>, boolean, string]>([
    [{}, true, 'dark'],
    [{}, false, 'light'],
    [{ [APPEARANCE_KEY]: 'light' }, true, 'light'],
    [{ [APPEARANCE_KEY]: 'dark' }, false, 'dark'],
  ])('with %o stored and a dark preference %s sets %s', async (stored, dark, scheme) => {
    const { root } = setUp(stored, dark)
    await nextTick()
    expect(root.dataset.appearance).toBe(scheme)
  })

  it('follows the system while the choice is system', async () => {
    const { query, root } = setUp({}, false)
    query.set(true)
    await nextTick()
    expect(root.dataset.appearance).toBe('dark')
  })

  it.each<[Appearance, string, null | string]>([
    ['dark', 'dark', 'dark'],
    ['light', 'light', 'light'],
    ['system', 'dark', null],
  ])('choosing %s sets %s and stores %s', async (choice, scheme, stored) => {
    const { root, storage, theme } = setUp({ [APPEARANCE_KEY]: 'light' }, true)
    theme.choose(choice)
    await nextTick()
    expect({
      appearance: theme.appearance.value,
      scheme: root.dataset.appearance,
      stored: storage.getItem(APPEARANCE_KEY),
    }).toEqual({ appearance: choice, scheme, stored })
  })

  it('stops following the system once its scope ends', async () => {
    const { query, root, scope } = setUp({}, false)
    scope.stop()
    query.set(true)
    await nextTick()
    expect(root.dataset.appearance).toBe('light')
  })
})
