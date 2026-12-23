<script setup lang="ts">
// What the window says about the text while it is true, or for a few seconds (D3134): who holds the words where she
// typed or what was lost, the steps that wait or waited, and who else wrote while the devices were apart. No mock
// exists for it (design/README.md): it takes the footer's plain look, and is not there while there is nothing to say.
import type { TextNotes } from '~/lib/window-state'

defineProps<{ notes: TextNotes }>()
</script>

<template>
  <div class="notes" :class="{ quiet: !notes.text && !notes.steps.length && !notes.alsoWrote.length }">
    <p role="status" data-testid="text-note">{{ notes.text }}</p>
    <ul role="status" data-testid="step-notes">
      <li v-for="note in notes.steps" :key="note.key">{{ note.text }}</li>
    </ul>
    <ul role="status">
      <li v-for="note in notes.alsoWrote" :key="note.key" data-testid="also-wrote">{{ note.text }}</li>
    </ul>
  </div>
</template>

<style scoped>
.notes {
  padding: 6px 14px;
  background: var(--surface);
  border-top: 1px solid var(--line);
  font-size: 13px;
  color: var(--text);
}
.notes.quiet {
  padding: 0;
  border: 0;
}
.notes p,
.notes ul {
  margin: 0;
  padding: 0;
  list-style: none;
}
</style>
