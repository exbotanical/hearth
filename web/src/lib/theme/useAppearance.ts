import type { ComputedRef, Ref } from 'vue'

import { computed, onScopeDispose, ref, watchEffect } from 'vue'

import { resolveScheme, storeAppearance, storedAppearance } from './appearance'

import type { Appearance, ColorScheme, DarkPreference } from './appearance'

/**
 * Sets `data-appearance` on `root` to the colour scheme of this browser's stored choice and the
 * system preference; `choose` stores a new choice.
 */
export function useAppearance(
  preference: DarkPreference,
  storage: Pick<Storage, 'getItem' | 'removeItem' | 'setItem'>,
  root: HTMLElement,
): {
  appearance: Readonly<Ref<Appearance>>
  scheme: ComputedRef<ColorScheme>
  choose: (appearance: Appearance) => void
} {
  const appearance = ref(storedAppearance(storage))
  const prefersDark = ref(preference.dark)
  onScopeDispose(
    preference.watch(dark => {
      prefersDark.value = dark
    }),
  )

  const scheme = computed(() => resolveScheme(appearance.value, prefersDark.value))
  watchEffect(() => {
    root.dataset.appearance = scheme.value
  })

  function choose(next: Appearance): void {
    storeAppearance(storage, next)
    appearance.value = next
  }

  return { appearance, scheme, choose }
}
