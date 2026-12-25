<script setup lang="ts">
import EnabledSwitch from './EnabledSwitch.vue'
import HealthBadge from './HealthBadge.vue'

import type { UnitRow } from '../../api/schema'

defineProps<{ unit: UnitRow; busy: boolean }>()
const emit = defineEmits<{ toggle: [enabled: boolean] }>()
</script>

<template>
  <article
    class="card"
    :data-test="`unit-${unit.id}`"
    :aria-labelledby="`unit-${unit.id}-name`"
  >
    <header class="head">
      <h3 :id="`unit-${unit.id}-name`" class="name">{{ unit.name }}</h3>
      <HealthBadge :health="unit.health" />
    </header>
    <dl class="facts">
      <div>
        <dt>Id</dt>
        <dd>
          <code>{{ unit.id }}</code>
        </dd>
      </div>
      <div>
        <dt>PID</dt>
        <dd data-test="pid">{{ unit.pid ?? '–' }}</dd>
      </div>
      <div>
        <dt>Port</dt>
        <dd data-test="port">{{ unit.port ?? '–' }}</dd>
      </div>
      <div class="wide">
        <dt>File</dt>
        <dd class="path mono" data-test="path" :title="unit.path">{{ unit.path }}</dd>
      </div>
    </dl>
    <footer class="foot">
      <a
        v-if="unit.web"
        class="open"
        :href="`/${unit.id}/`"
        :aria-label="`Open ${unit.name}`"
      >
        Open
      </a>
      <EnabledSwitch
        :checked="unit.enabled"
        :label="`${unit.name} enabled`"
        :busy="busy"
        @change="enabled => emit('toggle', enabled)"
      />
    </footer>
  </article>
</template>

<style scoped>
.card {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
  min-width: 0;
  padding: 1rem;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
  box-shadow: 0 1px 2px var(--shadow);
}

.head {
  display: flex;
  gap: 0.75rem;
  align-items: baseline;
  justify-content: space-between;
}

.name {
  min-width: 0;
  margin: 0;
  overflow-wrap: anywhere;
  font-size: 1rem;
  font-weight: 600;
}

.facts {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 0.5rem 1rem;
  margin: 0;
}

.facts .wide {
  grid-column: 1 / -1;
}

dt {
  font-size: 0.75rem;
  color: var(--text-2);
}

dd {
  margin: 0;
}

.path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-2);
}

.foot {
  display: flex;
  gap: 1rem;
  align-items: center;
  justify-content: space-between;
  margin-top: auto;
}

.foot .enabled {
  margin-left: auto;
}

.open {
  font-weight: 600;
}
</style>
