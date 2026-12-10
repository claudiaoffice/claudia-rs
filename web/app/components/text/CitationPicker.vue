<script setup lang="ts">
// Insert ▸ Citation… (E9.16, D2186): the picker opens at the caret and lists the bibliography by the entries' names,
// with their titles and citation keys, and finds them by any of those, their authors or their year. A citation holds
// the entry's id, so renaming the entry later changes nothing in the text. "Stands" says how it stands in the
// sentence; what it then reads as is the text's citation style's, worked out by the server.
//
// Keys: type to search; ↑↓ choose; Tab to "Stands"; Enter puts it in; Esc closes. The list is a listbox with the
// search field as its combobox. Citing several entries at once (Shift+Enter) and page numbers come later.
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from '~/lib/i18n'
import { findEntries, type BibliographyEntry } from '~/lib/bibliography'
import type { CiteMode } from '~/lib/references'

const { t } = useI18n()

const props = defineProps<{ x: number; y: number; entries: readonly BibliographyEntry[] }>()
const emit = defineEmits<{ choose: [entry: string, mode: CiteMode]; close: [] }>()

const query = ref('')
const active = ref(0)
const mode = ref<CiteMode>('paren')
const field = ref<HTMLInputElement | null>(null)

const rows = computed(() => findEntries(props.entries, query.value))
const chosen = computed(() => rows.value[active.value] ?? null)
watch(query, () => (active.value = 0))
onMounted(() => field.value?.focus())

const MODES: { mode: CiteMode; label: () => string }[] = [
  { mode: 'paren', label: () => t('In parentheses') },
  { mode: 'text', label: () => t('In the sentence') },
]

function optionId(entry: BibliographyEntry) {
  return `cite-entry-${entry.id}`
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    active.value = Math.min(rows.value.length - 1, active.value + 1)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    active.value = Math.max(0, active.value - 1)
  } else if (event.key === 'Enter') {
    event.preventDefault()
    put()
  }
}

function put() {
  if (chosen.value) emit('choose', chosen.value.id, mode.value)
}
</script>

<template>
  <Popover :x="x" :y="y" :width="440" :label="t('Citation')" @close="emit('close')">
    <div class="picker" data-testid="citation-picker" @keydown.esc.stop="emit('close')">
      <input
        ref="field"
        v-model="query"
        class="search"
        type="search"
        role="combobox"
        aria-autocomplete="list"
        aria-controls="cite-entries"
        :aria-expanded="rows.length > 0"
        :aria-activedescendant="chosen ? optionId(chosen) : undefined"
        :aria-label="t('Search the bibliography')"
        :placeholder="t('Search the bibliography')"
        autocomplete="off"
        @keydown="onKey"
      >
      <div id="cite-entries" class="list" role="listbox" :aria-label="t('Entries')">
        <div
          v-for="(entry, at) in rows"
          :id="optionId(entry)"
          :key="entry.id"
          class="row"
          role="option"
          data-testid="citation-entry"
          :aria-selected="chosen?.id === entry.id"
          :class="{ on: chosen?.id === entry.id }"
          @pointerdown.prevent="active = at"
          @dblclick="put"
        >
          <span class="name">{{ entry.name }}</span>
          <span v-if="entry.title" class="title">{{ entry.title }}</span>
          <span class="key">{{ entry.key }}</span>
        </div>
        <p v-if="!entries.length" class="empty">{{ t('This text has no bibliography entries yet: add them with Tools ▸ Bibliography…') }}</p>
        <p v-else-if="!rows.length" class="empty">{{ t('No entry of the bibliography has these words.') }}</p>
      </div>
      <div class="modes" role="radiogroup" :aria-label="t('Stands')">
        <span class="label">{{ t('Stands') }}</span>
        <button v-for="m in MODES" :key="m.mode" type="button" role="radio" :aria-checked="mode === m.mode" :class="{ on: mode === m.mode }" @click="mode = m.mode">
          {{ m.label() }}
        </button>
      </div>
      <p class="keys">{{ t('↑↓ choose · Tab to “Stands” · Enter puts it in · Esc closes') }}</p>
    </div>
  </Popover>
</template>

<style scoped>
.picker {
  display: grid;
  gap: 8px;
}
.search {
  width: 100%;
  padding: 6px 8px;
  border: 1.5px solid var(--iris);
  border-radius: 6px;
  font: inherit;
}
.list {
  max-height: 280px;
  overflow: auto;
}
.row {
  display: grid;
  gap: 1px;
  padding: 5px 8px;
  border-radius: 4px;
  cursor: pointer;
}
.row.on {
  background: color-mix(in srgb, var(--iris) 16%, transparent);
  box-shadow: inset 3px 0 0 var(--iris);
}
.name {
  font-weight: 600;
}
.title {
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.key {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--muted);
}
.empty {
  color: var(--muted);
  font-style: italic;
}
.modes {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  align-items: center;
}
.modes .label {
  color: var(--muted);
  margin-right: 4px;
}
.modes button {
  font: inherit;
  font-size: 12px;
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid var(--line-field);
  background: var(--surface);
}
.modes button.on {
  border-color: var(--iris);
  font-weight: 600;
}
.keys {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}
</style>
