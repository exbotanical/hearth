<script setup lang="ts">
import { APPEARANCES } from '../../lib/theme/appearance'

import type { Appearance } from '../../lib/theme/appearance'

const appearance = defineModel<Appearance>({ required: true })

const LABELS: Record<Appearance, string> = {
  system: 'System',
  light: 'Light',
  dark: 'Dark',
}
</script>

<template>
  <fieldset class="picker" data-test="appearance">
    <legend class="visually-hidden">Appearance</legend>
    <label v-for="option in APPEARANCES" :key="option" class="option">
      <input v-model="appearance" type="radio" name="appearance" :value="option" />
      <span>{{ LABELS[option] }}</span>
    </label>
  </fieldset>
</template>

<style scoped>
.picker {
  display: inline-flex;
  margin: 0;
  padding: 0.15rem;
  border: 1px solid var(--line);
  border-radius: 999px;
  background: var(--surface);
}

.option {
  position: relative;
  padding: 0.2rem 0.75rem;
  border-radius: 999px;
  font-size: 0.85rem;
  color: var(--text-2);
  cursor: pointer;
}

.option input {
  position: absolute;
  inset: 0;
  margin: 0;
  opacity: 0;
  cursor: pointer;
}

.option:has(input:checked) {
  color: var(--text);
  background: var(--surface-2);
}

.option:has(input:focus-visible) {
  outline: 2px solid var(--focus);
  outline-offset: 1px;
}
</style>
