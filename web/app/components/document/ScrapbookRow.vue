<script setup lang="ts">
// One note of the scrapbook as a row (D1117): a kind icon, the first words, and a ring with the number of its places.
// The row is what is dragged onto a folder; it is a <div> with the role of a button, as Firefox starts no drag from a
// <button>, and it opens with a click, Enter or Space like one.
import { computed } from 'vue'
import { useI18n } from '~/lib/i18n'
import { firstWords, NOTE_TYPE, type ScrapbookNote } from '~/lib/scrapbook'

const props = defineProps<{ note: ScrapbookNote; selected: boolean }>()
const emit = defineEmits<{ select: [] }>()

/** The note's id goes along, as its own kind and as plain text, which every browser carries. */
function onDragStart(event: DragEvent) {
  const data = event.dataTransfer
  if (!data) return
  data.setData(NOTE_TYPE, props.note.id)
  data.setData('text/plain', props.note.id)
  data.effectAllowed = 'move'
}

function onKey(event: KeyboardEvent) {
  if (event.key !== 'Enter' && event.key !== ' ') return
  event.preventDefault()
  emit('select')
}
const { t } = useI18n()

const title = computed(() => firstWords(props.note.text) || (props.note.kind === 'image' ? t('Picture') : t('(empty)')))
</script>

<template>
  <div
    role="button"
    tabindex="0"
    class="row"
    :class="{ selected }"
    :aria-expanded="selected"
    draggable="true"
    data-testid="scrapbook-row"
    :data-note="note.id"
    @click="emit('select')"
    @keydown="onKey"
    @dragstart="onDragStart"
  >
    <span class="kind" aria-hidden="true">
      <svg v-if="note.kind === 'image'" viewBox="0 0 16 13" width="16" height="13"><rect x="0.7" y="0.7" width="14.6" height="11.6" rx="2" fill="none" stroke="currentColor" stroke-width="1.4" /><path d="M2 11 L6 6 L9 9 L11 7 L14 11" fill="none" stroke="currentColor" stroke-width="1.4" /></svg>
      <svg v-else viewBox="0 0 16 16" width="16" height="16"><path d="M2 3 H14 M2 8 H14 M2 13 H9" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" /></svg>
    </span>
    <span class="title">{{ title }}</span>
    <span v-if="note.pins.length" class="places" :aria-label="t('{n} places', { n: note.pins.length })"><span class="ring" aria-hidden="true" />{{ note.pins.length }}</span>
  </div>
</template>

<style scoped>
.row {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 6px;
  border: 0;
  border-radius: 8px;
  background: none;
  font: inherit;
  color: var(--ink);
  text-align: left;
  cursor: pointer;
  user-select: none;
}
.row:focus-visible {
  outline: 2px solid var(--iris);
  outline-offset: 1px;
}
.row:hover,
.row.selected {
  background: var(--mist);
}
.row.selected .title {
  font-weight: 600;
}
.kind {
  flex: none;
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  border-radius: 6px;
  background: color-mix(in srgb, var(--iris) 14%, transparent);
}
.title {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.places {
  display: flex;
  align-items: center;
  gap: 2px;
  color: var(--iris);
  font-family: var(--font-mono);
  font-size: 11px;
}
.ring {
  width: 9px;
  height: 9px;
  border: 1.4px solid var(--iris);
  border-radius: 50%;
}
</style>
