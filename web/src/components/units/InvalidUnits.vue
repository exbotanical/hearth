<script setup lang="ts">
import type { InvalidUnit } from '../../api/schema'

defineProps<{ units: InvalidUnit[] }>()
</script>

<template>
  <section aria-labelledby="invalid-heading" data-test="invalid-units">
    <h2 id="invalid-heading">Invalid units</h2>
    <ul class="list">
      <li
        v-for="invalid in units"
        :key="invalid.path"
        class="item"
        data-test="invalid-unit"
      >
        <span class="unit">{{ invalid.unit }}</span>
        <span class="path mono" :title="invalid.path">{{ invalid.path }}</span>
        <span class="reason">{{ invalid.reason }}</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.list {
  display: grid;
  gap: 0.5rem;
  margin: 0;
  padding: 0;
  list-style: none;
}

.item {
  display: grid;
  grid-template-columns: minmax(8rem, auto) minmax(0, 1fr);
  gap: 0.25rem 1rem;
  padding: 0.75rem 1rem;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  background: var(--surface);
}

.unit {
  font-weight: 600;
}

.path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-2);
}

.reason {
  grid-column: 1 / -1;
}
</style>
