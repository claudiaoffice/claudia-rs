<script setup lang="ts">
// Tools ▸ Bibliography… (E9.15 slice 1, D2181; mock-up `notes/mockups/bib-2-panel-composes.svg`): the BibTeX entries of
// the text in a floating panel over the right of it, moved by its header like Search & replace (D282). Each entry shows
// its name (worked out from it until somebody renames it, D2185), its title and its citation key. Add Entry… asks for one entry as BibTeX (its dialog is the
// workspace's, so that its Esc does not close the panel too). Sources, citations and link states come in later slices.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { ComposesWindowSession } from '~/lib/window-session'
import type { BibliographyEntry } from '~/lib/bibliography'
import { useDraggable } from '~/lib/use-draggable'
import { remember, rememberedText } from '~/lib/storage'
import { translate as t } from '~/lib/i18n'

const props = defineProps<{ session: ComposesWindowSession }>()
const emit = defineEmits<{ close: []; add: []; rename: [entry: BibliographyEntry] }>()
const state = props.session.state

const root = ref<HTMLElement | null>(null)
const addButton = ref<HTMLButtonElement | null>(null)
const { offset, moving, start: startMove, key: moveKey, refit } = useDraggable(root, 'bibliography-panel')

// ------------------------------------------------------------------------------ where the panel was left
const placeKey = `claudia.bibliography.place.${state.host}.${state.me.user}.${state.doc}`
function restorePlace() {
  try {
    const kept = JSON.parse(rememberedText(placeKey) || 'null') as { x?: unknown; y?: unknown } | null
    if (kept && typeof kept.x === 'number' && typeof kept.y === 'number') offset.value = { x: kept.x, y: kept.y }
  } catch {
    // a place that cannot be read is no place: the panel opens where it opens first
  }
}
restorePlace()
watch(offset, (place) => remember(placeKey, JSON.stringify(place)))

const entries = computed(() => state.bibliography)
const canAdd = computed(() => !props.session.readOnly)

function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.stopPropagation()
    return emit('close')
  }
  if ((event.target as Element).closest('header')) moveKey(event) // Alt+arrows move the panel from its header only
}

defineExpose({ focus: () => addButton.value?.focus() })

onMounted(() => {
  window.addEventListener('resize', refit)
  refit() // a place kept in a larger window may lie outside this one
  if (canAdd.value) addButton.value?.focus()
  else root.value?.querySelector<HTMLElement>('.icon')?.focus()
})
onBeforeUnmount(() => window.removeEventListener('resize', refit))
</script>

<template>
  <aside ref="root" class="bibliography" :class="{ moving }" :aria-label="t('Bibliography')" :style="{ '--dx': `${offset.x}px`, '--dy': `${offset.y}px` }" data-testid="bibliography-panel" @keydown="onKey">
    <header @pointerdown="startMove">
      <svg class="grip" viewBox="0 0 10 16" width="10" height="16" aria-hidden="true"><circle cx="2.5" cy="3" r="1.4" /><circle cx="7.5" cy="3" r="1.4" /><circle cx="2.5" cy="8" r="1.4" /><circle cx="7.5" cy="8" r="1.4" /><circle cx="2.5" cy="13" r="1.4" /><circle cx="7.5" cy="13" r="1.4" /></svg>
      <h2>{{ t('Bibliography') }}</h2>
      <button type="button" class="icon" :aria-label="t('Close')" @click="emit('close')">✕</button>
    </header>
    <ul class="entries" :aria-label="t('Entries')">
      <li v-for="entry in entries" :key="entry.id" class="entry" data-testid="bibliography-entry">
        <span class="name">{{ entry.name }}</span>
        <span v-if="entry.title" class="title">{{ entry.title }}</span>
        <span class="key">{{ entry.key }}</span>
        <button v-if="canAdd" type="button" class="link rename" :aria-label="t('Rename {name}…', { name: entry.name })" @click="emit('rename', entry)">{{ t('Rename…') }}</button>
      </li>
      <li v-if="entries.length === 0" class="empty">{{ t('This text has no bibliography entries yet.') }}</li>
    </ul>
    <footer>
      <button v-if="canAdd" ref="addButton" type="button" class="link" data-testid="bibliography-add" @click="emit('add')">{{ t('Add Entry…') }}</button>
      <p v-else class="hint">{{ t('You can look at the bibliography, not add to it.') }}</p>
    </footer>
  </aside>
</template>

<style scoped>
.bibliography {
  position: fixed;
  z-index: 40;
  /* `--dx` and `--dy` are how far the person has moved it (as Search & replace, UX-39); it floats over the right of the
   * text and keeps its size. */
  top: calc(140px + var(--dy, 0px));
  right: calc(16px - var(--dx, 0px));
  max-height: calc(100vh - 196px);
  width: 340px;
  max-width: calc(100vw - 32px);
  display: flex;
  flex-direction: column;
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--line);
  border-radius: var(--radius-floating);
  box-shadow: var(--shadow);
  font-size: 13px;
  overflow: hidden;
}
header {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 10px 12px 8px 14px;
  border-bottom: 1px solid var(--line);
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.moving header {
  cursor: grabbing;
}
.grip {
  flex: none;
  margin-right: 6px;
  fill: var(--muted);
}
header h2 {
  flex: 1;
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}
.icon {
  border: 0;
  background: none;
  color: var(--muted);
  font: inherit;
  width: 28px;
  height: 28px;
  border-radius: 7px;
  cursor: pointer;
}
.icon:hover {
  background: var(--mist);
  color: var(--text);
}
.entries {
  flex: 1 1 auto;
  margin: 0;
  padding: 6px;
  list-style: none;
  overflow-y: auto;
}
.entry {
  display: grid;
  gap: 2px;
  padding: 8px 10px;
  border-radius: 6px;
}
.entry + .entry {
  border-top: 1px solid var(--line);
}
.key {
  color: var(--muted);
  justify-self: start;
  font-family: var(--font-mono);
  font-size: 12px;
}
.name {
  font-weight: 600;
}
.rename {
  justify-self: start;
  font-size: 12px;
}
.title {
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.empty {
  padding: 10px 8px;
  color: var(--muted);
}
footer {
  border-top: 1px solid var(--line);
  padding: 10px 14px;
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--iris);
  font: inherit;
  cursor: pointer;
}
.link:focus-visible {
  outline: 2px solid var(--iris);
  outline-offset: 2px;
}
.hint {
  margin: 0;
  color: var(--muted);
  font-size: 11.5px;
}
</style>
