<script setup lang="ts">
const props = defineProps<{ checked: boolean; label: string; busy: boolean }>()
const emit = defineEmits<{ change: [enabled: boolean] }>()

function flip(): void {
  if (!props.busy) {
    emit('change', !props.checked)
  }
}
</script>

<template>
  <span class="enabled">
    <span aria-hidden="true">Enabled</span>
    <button
      type="button"
      role="switch"
      class="switch"
      data-test="enabled-switch"
      :aria-checked="checked"
      :aria-label="label"
      :aria-busy="busy"
      :aria-disabled="busy"
      @click="flip"
    >
      <span class="thumb" aria-hidden="true" />
    </button>
  </span>
</template>

<style scoped>
.enabled {
  display: inline-flex;
  gap: 0.5rem;
  align-items: center;
  font-size: 0.875rem;
  color: var(--text-2);
}

.switch {
  position: relative;
  width: 2.5rem;
  height: 1.4rem;
  padding: 0;
  border: 0;
  border-radius: 999px;
  background: var(--switch-off);
  cursor: pointer;
  transition: background-color 120ms;
}

.switch[aria-checked='true'] {
  background: var(--accent);
}

.switch[aria-busy='true'] {
  cursor: progress;
  opacity: 0.7;
}

.thumb {
  position: absolute;
  top: 0.2rem;
  left: 0.2rem;
  width: 1rem;
  height: 1rem;
  border-radius: 50%;
  background: var(--thumb);
  transition: transform 120ms;
}

.switch[aria-checked='true'] .thumb {
  transform: translateX(1.1rem);
}

@media (prefers-reduced-motion: reduce) {
  .switch,
  .thumb {
    transition: none;
  }
}
</style>
