<script setup lang="ts">
import { computed } from 'vue'

import ErrorBanner from './components/common/ErrorBanner.vue'
import AppHeader from './components/header/AppHeader.vue'
import InvalidUnits from './components/units/InvalidUnits.vue'
import UnitCard from './components/units/UnitCard.vue'
import { useAppearance } from './lib/theme/useAppearance'
import { useDashboard } from './lib/units/useDashboard'

import type { Fetch } from './api/units'
import type { VisibilitySource } from './lib/poll/poller'
import type { Appearance, DarkPreference } from './lib/theme/appearance'

const props = defineProps<{
  fetcher: Fetch
  page: VisibilitySource
  preference: DarkPreference
  storage: Pick<Storage, 'getItem' | 'removeItem' | 'setItem'>
  root: HTMLElement
}>()

const theme = useAppearance(props.preference, props.storage, props.root)
const appearance = computed({
  get: () => theme.appearance.value,
  set: (next: Appearance) => {
    theme.choose(next)
  },
})
const { dashboard, error, pending, toggle } = useDashboard(props.fetcher, props.page)
</script>

<template>
  <AppHeader v-model:appearance="appearance" />
  <main class="page">
    <ErrorBanner :message="error" />
    <p v-if="dashboard === null && error === null" class="empty">Loading the units…</p>
    <template v-if="dashboard !== null">
      <section aria-labelledby="units-heading">
        <h2 id="units-heading">Units</h2>
        <p v-if="dashboard.units.length === 0" class="empty">
          No unit file has an [X-Hearth] section.
        </p>
        <div v-else class="grid" data-test="unit-grid">
          <UnitCard
            v-for="unit in dashboard.units"
            :key="unit.id"
            :unit="unit"
            :busy="pending.has(unit.id)"
            @toggle="enabled => toggle(unit.id, enabled)"
          />
        </div>
      </section>
      <InvalidUnits v-if="dashboard.invalid.length > 0" :units="dashboard.invalid" />
    </template>
  </main>
</template>

<style scoped>
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, 19rem), 1fr));
  gap: 1rem;
}
</style>
