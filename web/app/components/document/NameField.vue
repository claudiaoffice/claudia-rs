<script setup lang="ts">
// A thing's name where it is shown, and a click on it to change it (E10.35, D1752): the name is a button ("Rename
// Picture 1") with a pencil when pointed at; a click opens a field with the whole name selected. Enter saves, and a
// name the server refuses keeps the field open with the entry (the server's sentence says who has it); Esc cancels; a
// click elsewhere saves a name that is fine and otherwise puts the old one back; Tab saves and asks for the next name.
// 1 to 60 characters, a counter from 50. Held by a colleague or for a viewer: the name as text. The rules are the
// server's (`rename_thing`, D550); nothing here judges a name but its length.
import { nextTick, ref } from 'vue'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const MAX = 60
const COUNT_FROM = 50

const props = defineProps<{
  name: string
  /** May the person change it (an editor, and nobody else holds the thing)? */
  editable: boolean
  /** Who holds the thing, when a colleague does: the name says so where it is pointed at. */
  heldBy?: string | null
  /** Give the thing this name; false where the server refused it (and said why). */
  rename: (name: string) => Promise<boolean>
}>()
const emit = defineEmits<{
  /** Tab saved the name: the next name in a list opens. */
  next: []
  /** Left empty and given up: the old name stays (the page says so). */
  empty: []
  /** The field opened or closed. */
  editing: [open: boolean]
}>()

const editing = ref(false)
const entry = ref('')
const field = ref<HTMLInputElement | null>(null)
let saving = false

/** Open the field with the whole name selected (a click, F2 in a list, Tab from the row before). */
function open() {
  if (!props.editable || editing.value) return
  entry.value = props.name
  editing.value = true
  emit('editing', true)
  void nextTick(() => {
    field.value?.focus()
    field.value?.select()
  })
}
function close() {
  editing.value = false
  emit('editing', false)
}
/** Save what was typed: true when the field may close (saved, or nothing changed). */
async function save(): Promise<boolean> {
  const name = entry.value.trim()
  if (!name) return false
  if (name === props.name) return true
  saving = true
  try {
    return await props.rename(name)
  } finally {
    saving = false
  }
}
async function onKey(event: KeyboardEvent) {
  event.stopPropagation() // the keys are the field's: not the slide's, the list's or the menus'
  if (event.key === 'Escape') {
    event.preventDefault()
    return close()
  }
  if (event.key === 'Enter' || event.key === 'Tab') {
    event.preventDefault()
    if (!entry.value.trim()) return emit('empty')
    if (!(await save())) return // refused: the field stays open with the entry
    close()
    if (event.key === 'Tab') emit('next')
  }
}
/** A click elsewhere: a name that is fine is saved; an empty or refused one gives the old name back. */
async function onBlur() {
  if (!editing.value || saving) return
  if (!entry.value.trim()) {
    emit('empty')
    return close()
  }
  await save()
  close()
}

defineExpose({ open })
</script>

<template>
  <span class="name-field" data-testid="name-field">
    <template v-if="editing">
      <input
        ref="field"
        v-model="entry"
        class="entry"
        data-testid="name-entry"
        type="text"
        :maxlength="MAX"
        :aria-label="t('Name of {name}', { name })"
        @keydown="onKey"
        @blur="onBlur"
        @pointerdown.stop
        @click.stop
      >
    </template>
    <button
      v-else-if="editable"
      type="button"
      class="shown editable"
      data-testid="name-button"
      :aria-label="t('Rename {name}', { name })"
      @pointerdown.stop
      @click.stop="open"
    >
      {{ name }}
    </button>
    <span v-else class="shown" data-testid="name-text" :title="heldBy ? t('{user} holds {name}', { user: heldBy, name }) : undefined">{{ name }}</span>
    <!-- the counter, from 50 characters on (a live region is on the page before what it says) -->
    <span class="count" data-testid="name-count" aria-live="polite">{{ editing && entry.length >= COUNT_FROM ? `${entry.length} / ${MAX}` : '' }}</span>
  </span>
</template>

<style scoped>
.name-field {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}
.shown {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.editable {
  border: 0;
  padding: 0;
  background: transparent;
  color: inherit;
  font: inherit;
  cursor: text;
}
.editable:hover,
.editable:focus-visible {
  text-decoration: underline;
}
.editable:focus-visible {
  outline: 2px solid var(--iris);
  outline-offset: 1px;
}
/* the pencil, shown where the name is pointed at or focused; drawn, so that it is no part of the name's text */
.editable::after {
  content: '✎';
  margin-left: 4px;
  visibility: hidden;
}
.editable:hover::after,
.editable:focus-visible::after {
  visibility: visible;
}
.entry {
  width: 100%;
  min-width: 8em;
  font: inherit;
  padding: 1px 4px;
  border: 1px solid var(--iris);
  border-radius: 4px;
}
.count {
  color: var(--muted);
  font-size: 11px;
  white-space: nowrap;
}
</style>
