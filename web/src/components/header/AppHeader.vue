<script setup lang="ts">
import AppearancePicker from './AppearancePicker.vue'

import type { Appearance } from '../../lib/theme/appearance'

const appearance = defineModel<Appearance>('appearance', { required: true })
</script>

<template>
  <header class="appbar">
    <div class="brand">
      <img src="/favicon.svg" alt="" width="32" height="32" />
      <h1>hearth</h1>
    </div>
    <AppearancePicker v-model="appearance" />
  </header>
</template>

<style scoped>
.appbar {
  display: flex;
  flex-wrap: wrap;
  gap: 1rem;
  align-items: center;
  justify-content: space-between;
  padding: 0.75rem 1.5rem;
  border-bottom: 1px solid var(--line);
  background: var(--surface);
}

.brand {
  display: flex;
  gap: 0.6rem;
  align-items: center;
}

.brand img {
  border-radius: 7px;
}

h1 {
  margin: 0;
  font-size: 1.25rem;
  font-weight: 650;
  letter-spacing: 0.01em;
}
</style>
