<script setup lang="ts">
// What the front page says above its lists: why a file was refused, and what was done.
defineProps<{ refusal: string; notice: string }>()
</script>

<template>
  <p v-if="refusal" class="error refusal" role="alert">{{ refusal }}</p>
  <div role="status">
    <p v-if="notice" class="notice">{{ notice }}</p>
  </div>
</template>

<style scoped>
.error {
  color: var(--rose);
  margin: 0;
}
.refusal {
  margin: 0 0 14px;
}
.notice {
  margin: 0 0 12px;
  padding: 8px 12px;
  border-radius: 9px;
  background: var(--app-soft);
}
</style>
