<script setup lang="ts">
import { computed } from 'vue'

import { healthDisplay } from '../../lib/health/display'

import type { Health } from '../../api/schema'

const props = defineProps<{ health: Health }>()
const display = computed(() => healthDisplay(props.health))
</script>

<template>
  <span class="health" data-test="health">
    <span class="dot" :class="`tone-${display.tone}`" aria-hidden="true" />
    {{ display.label }}
  </span>
</template>

<style scoped>
.health {
  display: inline-flex;
  gap: 0.4rem;
  align-items: center;
  font-size: 0.875rem;
  white-space: nowrap;
}

.dot {
  width: 0.65rem;
  height: 0.65rem;
  border-radius: 50%;
}

.tone-ok {
  background: var(--tone-ok);
}

.tone-info {
  background: var(--tone-info);
}

.tone-warn {
  background: var(--tone-warn);
}

.tone-idle {
  background: var(--tone-idle);
}

.tone-danger {
  background: var(--tone-danger);
}
</style>
