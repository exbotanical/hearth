/** The appearance a person chooses: the system's colour scheme, or light or dark. */
export type Appearance = 'dark' | 'light' | 'system'

export type ColorScheme = 'dark' | 'light'

export const APPEARANCES: readonly Appearance[] = ['system', 'light', 'dark']

/** The local-storage key of this browser's choice; without it, the appearance is `system`. */
export const APPEARANCE_KEY = 'hearth.appearance'

/** The operating system's colour preference, and its changes. */
export interface DarkPreference {
  readonly dark: boolean
  watch: (listener: (dark: boolean) => void) => () => void
}

export function isAppearance(value: unknown): value is Appearance {
  return APPEARANCES.some(appearance => appearance === value)
}

/** Returns this browser's stored choice, or `system` when it has none or an unknown one. */
export function storedAppearance(storage: Pick<Storage, 'getItem'>): Appearance {
  const value = storage.getItem(APPEARANCE_KEY)
  return isAppearance(value) ? value : 'system'
}

/** Stores a choice of light or dark, and removes the stored choice for `system`. */
export function storeAppearance(
  storage: Pick<Storage, 'removeItem' | 'setItem'>,
  appearance: Appearance,
): void {
  if (appearance === 'system') {
    storage.removeItem(APPEARANCE_KEY)
  } else {
    storage.setItem(APPEARANCE_KEY, appearance)
  }
}

export function resolveScheme(appearance: Appearance, prefersDark: boolean): ColorScheme {
  if (appearance !== 'system') {
    return appearance
  }
  return prefersDark ? 'dark' : 'light'
}

/** The part of a `MediaQueryList` that the preference reads. */
export interface ColorSchemeQuery {
  readonly matches: boolean
  addEventListener: (
    type: 'change',
    listener: (event: { matches: boolean }) => void,
  ) => void
  removeEventListener: (
    type: 'change',
    listener: (event: { matches: boolean }) => void,
  ) => void
}

export function systemDarkPreference(
  matchMedia: (query: string) => ColorSchemeQuery,
): DarkPreference {
  const query = matchMedia('(prefers-color-scheme: dark)')
  return {
    get dark() {
      return query.matches
    },
    watch(listener) {
      const changed = (event: { matches: boolean }): void => {
        listener(event.matches)
      }
      query.addEventListener('change', changed)
      return () => {
        query.removeEventListener('change', changed)
      }
    },
  }
}
