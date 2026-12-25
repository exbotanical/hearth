<script setup lang="ts">
defineProps<{ message: null | string }>()
</script>

<template>
  <div role="alert" class="banner-region">
    <p v-if="message !== null" class="banner" data-test="error-banner">
      <strong>Request failed.</strong> {{ message }}
    </p>
  </div>
</template>

<style scoped>
.banner {
  margin: 0 0 1rem;
  padding: 0.75rem 1rem;
  border-radius: var(--radius);
  color: var(--banner-text);
  background: var(--banner-bg);
}
</style>
