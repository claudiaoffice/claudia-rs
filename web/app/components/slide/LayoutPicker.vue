<script setup lang="ts">
// The layout chip (E10.5, mock C in `notes/mockups/creates-layouts-offer.svg`): the layout the slide shown follows on
// the button, and a list of the layouts to choose, each with what it is for and how many slides follow it, ticked
// where the slide is. Choosing one puts the slide on it; "Edit This Layout…" at the bottom opens the layout editor.
// Format ▸ Layout ▸ Choose Layout… opens the same list from the keyboard (`open`).
import { computed, nextTick, ref } from 'vue'
import type { SlideSession } from '~/lib/slide-session'
import { layoutsToChoose, slidesCounted } from '~/lib/layout-editor'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ session: SlideSession; readonly: boolean; hint?: string }>()
const emit = defineEmits<{ edit: []; chosen: [] }>()

const state = props.session.state
const at = ref<{ x: number; y: number } | null>(null)
const button = ref<HTMLElement | null>(null)
const list = ref<HTMLElement | null>(null)
const currentId = computed(() => state.layoutOf[state.activeSlide] ?? '')
const current = computed(() => state.layouts.find((l) => l.id === currentId.value))
const offered = computed(() => layoutsToChoose(state.layouts, currentId.value))
/** Nothing to choose: a reader, a layout open in the editor, or a server that has no layouts. */
const off = computed(() => props.readonly || !!state.editing || !state.layouts.length || !state.activeSlide)

function toggle() {
  const r = button.value?.getBoundingClientRect()
  at.value = at.value ? null : { x: (r?.right ?? 0) - 300, y: (r?.bottom ?? 0) + 4 }
}

/** Open the list with the slide's layout focused (Choose Layout…). */
async function open() {
  if (off.value) return
  if (!at.value) toggle()
  await nextTick()
  const chosen = list.value?.querySelector<HTMLElement>('[aria-selected="true"]') ?? list.value?.querySelector<HTMLElement>('[role=option]')
  chosen?.focus()
}

/** The keys of the list (a listbox, BITV 4.1.2): the arrows, Home and End move between the layouts, Enter and Space
 *  choose the one focused. Each layout is an option itself, with nothing to press inside it. */
function onListKey(event: KeyboardEvent, id: string) {
  const options = [...(list.value?.querySelectorAll<HTMLElement>('[role=option]') ?? [])]
  const at = options.indexOf(event.currentTarget as HTMLElement)
  const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: options.length - 1 }[event.key]
  if (to !== undefined) {
    event.preventDefault()
    options[Math.max(0, Math.min(options.length - 1, to))]?.focus()
  } else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    void choose(id)
  }
}
defineExpose({ open })

async function choose(id: string) {
  at.value = null
  if (id === currentId.value || (await props.session.chooseLayout(id))) emit('chosen')
}

function edit() {
  at.value = null
  emit('edit')
}
</script>

<template>
  <div class="picker">
    <span class="caption" aria-hidden="true">{{ t('Layout') }}</span>
    <button
      ref="button"
      class="btn"
      type="button"
      aria-haspopup="listbox"
      :aria-expanded="!!at"
      :disabled="off"
      :title="t('Layout of this slide')"
      :aria-label="t('Layout of this slide: {name}', { name: current?.name ?? '—' })"
      data-testid="layout-picker"
      @mousedown.prevent
      @click="toggle"
    >
      <span class="name">{{ current?.name ?? '—' }}</span>
      <span class="caret" aria-hidden="true">▾</span>
    </button>
    <Popover v-if="at" :x="at.x" :y="at.y" :width="300" :anchor="button" :label="t('Layouts')" @close="at = null">
      <ul ref="list" class="list" role="listbox" :aria-label="t('Layouts')">
        <li
          v-for="(l, i) in offered"
          :key="l.id"
          role="option"
          class="option"
          :aria-selected="l.id === currentId"
          :tabindex="l.id === currentId || (!currentId && i === 0) ? 0 : -1"
          :data-layout="l.id"
          @click="choose(l.id)"
          @keydown="onListKey($event, l.id)"
        >
          <span class="tick" aria-hidden="true">{{ l.id === currentId ? '✓' : '' }}</span>
          <span class="what">
            <span class="label">{{ l.name }}</span>
            <span v-if="l.purpose" class="purpose">{{ l.purpose }}</span>
          </span>
          <span class="count mono">{{ slidesCounted(l.slides) }}</span>
        </li>
      </ul>
      <button type="button" class="edit" data-testid="layout-picker-edit" @click="edit">
        <span>{{ t('Edit This Layout…') }}</span><span v-if="hint" class="hint mono">{{ hint }}</span>
      </button>
    </Popover>
  </div>
</template>

<style scoped>
.picker {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}
.caption {
  font-size: 12px;
  color: var(--muted);
}
.btn {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 150px;
  height: 30px;
  padding: 0 8px 0 10px;
  border: 1px solid var(--line-field);
  border-radius: 8px;
  background: var(--surface);
}
.btn:hover:not(:disabled) {
  border-color: var(--app);
}
.btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: left;
  font-size: 13px;
}
.caret {
  color: var(--muted);
  font-size: 10px;
}
.list {
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 320px;
  overflow-y: auto;
}
.option {
  cursor: pointer;
}
.option,
.edit {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 8px;
  border: 0;
  border-radius: 7px;
  background: none;
  text-align: left;
  font-size: 13.5px;
}
.option:hover,
.option:focus-visible,
.edit:hover {
  background: var(--mist);
  color: var(--ink); /* `--mist` stays light in dark mode */
}
.tick {
  width: 14px;
  color: var(--app-text);
}
.what {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-width: 0;
}
.purpose,
.count,
.hint {
  font-size: 12px;
  color: var(--muted);
}
.edit {
  justify-content: space-between;
  margin-top: 4px;
  border-top: 1px solid var(--line);
  border-radius: 0 0 7px 7px;
  font-size: 13px;
}
</style>
