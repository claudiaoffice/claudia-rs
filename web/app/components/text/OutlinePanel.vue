<script setup lang="ts">
// View ▸ Document Outline (E9.12, D1983; mock-up `notes/mockups/composes-outline-panel.svg`): the headings of the text in a
// floating panel over the left of it, moved by its header like Search & replace (D282). A heading folds the headings
// inside it here only; the filter keeps the headings whose words hold it. A heading dragged here moves its whole
// section, as one step for everybody, and only to a place where it keeps its level (D1980–D1982); the text changes on
// the drop. Where the panel was left is kept for this document in this browser.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { ComposesWindowSession } from '~/lib/window-session'
import { dropTargets, outlineRows, sectionOf, stepTakesKeysBack, stepTarget, type OutlineRow } from '~/lib/sections'
import { useDraggable } from '~/lib/use-draggable'
import { colorOf, initial, inkOn } from '~/lib/people'
import { remember, rememberedText } from '~/lib/storage'
import { translate as t } from '~/lib/i18n'

const props = defineProps<{ session: ComposesWindowSession }>()
/** `show`: a click — the text shows the heading with the caret at its start, the row keeps the keyboard so that its keys
 * work at once (the owner, 2026-12-05). `go`: Enter or a double click — into the text, to write. */
const emit = defineEmits<{ close: []; show: [heading: string]; go: [heading: string]; menu: [at: { heading: string; x: number; y: number }] }>()
const state = props.session.state

const root = ref<HTMLElement | null>(null)
const list = ref<HTMLElement | null>(null)
const { offset, moving, start: startMove, key: moveKey, refit } = useDraggable(root, 'outline-panel')

// ------------------------------------------------------------------------------ where the panel was left (D1983)
const placeKey = `claudia.outline.place.${state.host}.${state.me.user}.${state.doc}`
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

// ------------------------------------------------------------------------------ the rows
const filter = ref('')
const folded = ref(new Set<string>())
const sections = computed(() => props.session.sections())
const rows = computed(() => outlineRows(sections.value, folded.value, filter.value))
const canMove = computed(() => !props.session.readOnly)
/** The section the caret is in: its heading is marked, and the mark follows the caret. */
const here = computed(() => {
  const at = state.selection?.focus.paragraph
  return at ? sectionOf(sections.value, state.paragraphs, at) : null
})
/** The colleagues writing in each section, by its heading (D1983). */
const writers = computed(() => props.session.sectionWriters())

/** The row the keyboard is on; the first row when none was chosen or the chosen one is no longer shown. */
const chosen = ref<string | null>(null)
const focusable = computed(() => (rows.value.some((r) => r.heading === chosen.value) ? chosen.value : (rows.value[0]?.heading ?? null)))

function toggle(heading: string) {
  const next = new Set(folded.value)
  if (!next.delete(heading)) next.add(heading)
  folded.value = next
}
function setFolded(all: boolean) {
  folded.value = new Set(all ? rows.value.filter((r) => r.inside > 0).map((r) => r.heading) : [])
}

// ------------------------------------------------------------------------------ dragging a section
interface Drag {
  heading: string
  from: number
  started: boolean
  /** Where it would land: before this heading, `null` the end, `undefined` nowhere yet. */
  place: string | null | undefined
  line: number
}
const drag = ref<Drag | null>(null)

function press(event: PointerEvent, row: OutlineRow) {
  if (event.button !== 0 || (event.target as Element).closest('.fold')) return
  chosen.value = row.heading
  drag.value = { heading: row.heading, from: event.clientY, started: false, place: undefined, line: 0 }
  window.addEventListener('pointermove', onDrag)
  window.addEventListener('pointerup', onDrop)
  window.addEventListener('pointercancel', cancelDrag)
}
function onDrag(event: PointerEvent) {
  const d = drag.value
  if (!d || !canMove.value) return
  if (!d.started && Math.abs(event.clientY - d.from) < 4) return
  d.started = true
  aim(d, event.clientY)
}
/** The shown place nearest to the pointer: just above a row a section may land before, or below the last row. */
function aim(d: Drag, y: number) {
  const box = list.value
  if (!box) return
  const top = box.getBoundingClientRect().top - box.scrollTop
  let best: { place: string | null; at: number } | null = null
  for (const place of dropTargets(sections.value, d.heading).places) {
    const at = edgeOf(box, place)
    if (at !== null && (!best || Math.abs(y - at) < Math.abs(y - best.at))) best = { place, at }
  }
  d.place = best?.place
  d.line = best ? best.at - top : 0
}
function edgeOf(box: HTMLElement, place: string | null): number | null {
  const shown = [...box.querySelectorAll<HTMLElement>('[data-heading]')]
  if (place === null) return shown.at(-1)?.getBoundingClientRect().bottom ?? null
  const row = shown.find((el) => el.dataset.heading === place)
  return row ? row.getBoundingClientRect().top : null
}
function onDrop() {
  const d = drag.value
  stopDrag()
  if (!d) return
  if (!d.started) {
    emit('show', d.heading)
    return focusRow(d.heading)
  }
  if (d.place !== undefined && d.place !== dropTargets(sections.value, d.heading).here) void move(d.heading, d.place)
}
function cancelDrag() {
  stopDrag()
}
function stopDrag() {
  drag.value = null
  window.removeEventListener('pointermove', onDrag)
  window.removeEventListener('pointerup', onDrop)
  window.removeEventListener('pointercancel', cancelDrag)
}

async function move(heading: string, before: string | null) {
  chosen.value = heading
  await props.session.moveSection(heading, before)
  await nextTick()
  takeKeysBack(heading)
}

/** Promote (`-1`) or demote (`1`) the heading (D1984), keeping it chosen. */
async function relevel(heading: string, by: 1 | -1) {
  await props.session.changeHeadingLevel(heading, by)
  await nextTick()
  takeKeysBack(heading)
}

/** Once a step is done (the server answered), its row takes the keyboard again, unless the person took it elsewhere
 * meanwhile (`stepTakesKeysBack`): asked when the row is focused, not before. */
function takeKeysBack(heading: string) {
  void nextTick(() => {
    const active = document.activeElement
    const onRow = active instanceof HTMLElement && list.value?.contains(active) ? active.closest<HTMLElement>('[data-heading]')?.dataset.heading : undefined
    if (!list.value || !stepTakesKeysBack(active, document.body, onRow, heading)) return
    chosen.value = heading
    ;[...list.value.querySelectorAll<HTMLElement>('[data-heading]')].find((el) => el.dataset.heading === heading)?.focus()
  })
}
function openMenu(event: MouseEvent, row: OutlineRow) {
  chosen.value = row.heading
  emit('menu', { heading: row.heading, x: event.clientX, y: event.clientY })
}

// ------------------------------------------------------------------------------ the keyboard
function focusRow(heading: string | null) {
  if (!heading || !list.value) return
  chosen.value = heading
  void nextTick(() => [...list.value!.querySelectorAll<HTMLElement>('[data-heading]')].find((el) => el.dataset.heading === heading)?.focus())
}
function onRowKey(event: KeyboardEvent, row: OutlineRow) {
  const at = rows.value.findIndex((r) => r.heading === row.heading)
  if (event.altKey && event.shiftKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
    event.preventDefault()
    event.stopPropagation()
    const before = canMove.value ? stepTarget(sections.value, row.heading, event.key === 'ArrowDown' ? 1 : -1) : undefined
    if (before !== undefined) void move(row.heading, before)
    return
  }
  if (event.altKey && event.shiftKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
    event.preventDefault()
    event.stopPropagation()
    if (canMove.value) void relevel(row.heading, event.key === 'ArrowLeft' ? -1 : 1)
    return
  }
  if ((event.shiftKey && event.key === 'F10') || event.key === 'ContextMenu') {
    event.preventDefault()
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect()
    return emit('menu', { heading: row.heading, x: box.left + 24, y: box.bottom })
  }
  if (event.altKey || event.ctrlKey || event.metaKey) return
  const step: Record<string, () => void> = {
    ArrowDown: () => focusRow(rows.value[at + 1]?.heading ?? null),
    ArrowUp: () => focusRow(rows.value[at - 1]?.heading ?? null),
    Home: () => focusRow(rows.value[0]?.heading ?? null),
    End: () => focusRow(rows.value.at(-1)?.heading ?? null),
    ArrowRight: () => row.folded && toggle(row.heading),
    ArrowLeft: () => (row.inside > 0 && !row.folded ? toggle(row.heading) : focusRow(outerRow(at))),
    Enter: () => emit('go', row.heading),
  }
  const act = step[event.key]
  if (!act) return
  event.preventDefault()
  act()
}
/** The row of the heading the row at `at` is inside, for ← on a row that has nothing to fold. */
function outerRow(at: number): string | null {
  const depth = rows.value[at]?.depth ?? 0
  for (let i = at - 1; i >= 0; i--) if (rows.value[i]!.depth < depth) return rows.value[i]!.heading
  return null
}
function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.stopPropagation()
    if (drag.value) return stopDrag()
    return emit('close')
  }
  if ((event.target as Element).closest('header')) moveKey(event) // Alt+arrows move the panel from its header only
}

function writerLabel(user: string) {
  return t('{name} is writing here', { name: user })
}
/** What a screen reader says of a row: its words and its heading level, which the tree's own level (the nesting) does
 * not always tell, and how many headings a folded one hides. */
function rowLabel(row: OutlineRow) {
  const said = { heading: row.text, level: row.level, count: row.inside }
  return row.folded ? t('{heading}, level {level}, {count} headings inside', said) : t('{heading}, level {level}', said)
}

defineExpose({ focus: () => focusRow(here.value ?? focusable.value) })

onMounted(() => {
  window.addEventListener('resize', refit)
  refit() // a place kept in a larger window may lie outside this one
  focusRow(here.value ?? focusable.value)
})
onBeforeUnmount(() => {
  stopDrag()
  window.removeEventListener('resize', refit)
})
</script>

<template>
  <aside ref="root" class="outline" :class="{ moving }" :aria-label="t('Document Outline')" :style="{ '--dx': `${offset.x}px`, '--dy': `${offset.y}px` }" data-testid="outline-panel" @keydown="onKey">
    <header @pointerdown="startMove">
      <svg class="grip" viewBox="0 0 10 16" width="10" height="16" aria-hidden="true"><circle cx="2.5" cy="3" r="1.4" /><circle cx="7.5" cy="3" r="1.4" /><circle cx="2.5" cy="8" r="1.4" /><circle cx="7.5" cy="8" r="1.4" /><circle cx="2.5" cy="13" r="1.4" /><circle cx="7.5" cy="13" r="1.4" /></svg>
      <h2>{{ t('Document Outline') }}</h2>
      <button type="button" class="icon" :aria-label="t('Close')" @click="emit('close')">✕</button>
    </header>
    <div class="tools">
      <input v-model="filter" type="search" class="filter" :placeholder="t('Filter headings')" :aria-label="t('Filter headings')" data-testid="outline-filter">
      <div class="folds">
        <button type="button" class="link" @click="setFolded(true)">{{ t('Fold all') }}</button>
        <span aria-hidden="true">·</span>
        <button type="button" class="link" @click="setFolded(false)">{{ t('Unfold all') }}</button>
      </div>
    </div>
    <ul ref="list" class="rows" role="tree" :aria-label="t('Headings')" :aria-describedby="canMove ? 'outline-hint' : undefined">
      <li
        v-for="row in rows"
        :key="row.heading"
        role="treeitem"
        class="row"
        :class="{ here: row.heading === here, lifted: drag?.started && drag.heading === row.heading, top: row.level === 1 }"
        :style="{ '--indent': row.indent }"
        :aria-level="row.depth + 1"
        :aria-expanded="row.inside > 0 ? !row.folded : undefined"
        :aria-current="row.heading === here ? 'location' : undefined"
        :aria-label="rowLabel(row)"
        :tabindex="row.heading === focusable ? 0 : -1"
        :data-heading="row.heading"
        @pointerdown="press($event, row)"
        @contextmenu.prevent="openMenu($event, row)"
        @dblclick="emit('go', row.heading)"
        @keydown="onRowKey($event, row)"
        @focus="chosen = row.heading"
      >
        <button v-if="row.inside > 0" type="button" class="fold" tabindex="-1" :aria-label="row.folded ? t('Unfold') : t('Fold')" @click.stop="toggle(row.heading)">
          <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true" :class="{ shut: row.folded }"><path d="M1 3 L9 3 L5 8 Z" /></svg>
        </button>
        <span v-else class="fold" aria-hidden="true" />
        <span class="words">{{ row.text || t('(a heading without words)') }}</span>
        <span v-if="row.folded" class="inside">{{ t('{count} inside', { count: row.inside }) }}</span>
        <span
          v-for="who in writers.get(row.heading) ?? []"
          :key="who"
          class="who"
          :title="writerLabel(who)"
          :aria-label="writerLabel(who)"
          :style="{ background: colorOf(state, who), color: inkOn(colorOf(state, who)) }"
        >{{ initial(who) }}</span>
      </li>
      <li v-if="rows.length === 0" class="empty" role="none">{{ filter ? t('No heading holds these words.') : t('This text has no headings yet. Give a paragraph a heading style to see it here.') }}</li>
      <li v-if="drag?.started && drag.place !== undefined" class="drop" role="none" :style="{ top: `${drag.line}px` }" aria-hidden="true" />
    </ul>
    <footer>
      <p id="outline-hint" class="hint">{{ canMove ? t('Drag a heading to move its section · Alt+Shift+↑↓ moves the chosen one, Alt+Shift+←→ changes its level') : t('You can look at the outline, not move sections.') }}</p>
    </footer>
  </aside>
</template>

<style scoped>
.outline {
  position: fixed;
  z-index: 40;
  /* `--dx` and `--dy` are how far the person has moved it (as Search & replace, UX-39); it floats over the left of the
   * text and keeps its size. */
  top: calc(140px + var(--dy, 0px));
  left: calc(16px + var(--dx, 0px));
  max-height: calc(100vh - 196px);
  width: 290px;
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
.tools {
  padding: 10px 12px 6px;
  border-bottom: 1px solid var(--line);
}
.filter {
  box-sizing: border-box;
  width: 100%;
  padding: 6px 10px;
  border: 1px solid var(--line-field);
  border-radius: 8px;
  background: var(--paper);
  color: var(--text);
  font: inherit;
}
.folds {
  display: flex;
  gap: 6px;
  margin-top: 6px;
  color: var(--muted);
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--iris);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}
.rows {
  position: relative;
  flex: 1 1 auto;
  margin: 0;
  padding: 6px 6px 8px;
  list-style: none;
  overflow-y: auto;
}
.row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-height: 26px;
  padding: 0 8px 0 calc(4px + var(--indent) * 16px);
  border-radius: 6px;
  cursor: pointer;
  touch-action: none;
  user-select: none;
}
.row.top .words {
  font-weight: 600;
}
.row:hover {
  background: var(--mist);
}
.row:focus-visible {
  outline: 2px solid var(--iris);
  outline-offset: -2px;
}
/* the section the caret is in: a bar, not only a tint (BITV, not by colour alone) */
.row.here {
  background: color-mix(in srgb, var(--iris) 12%, transparent);
  box-shadow: inset 3px 0 0 var(--iris);
}
.row.lifted {
  opacity: 0.45;
  outline: 1px dashed var(--muted);
  outline-offset: -1px;
}
.fold {
  flex: none;
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border: 0;
  padding: 0;
  background: none;
  fill: var(--muted);
  cursor: pointer;
}
.fold svg.shut {
  transform: rotate(-90deg);
}
.words {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.inside {
  color: var(--muted);
  font-size: 11px;
}
.who {
  flex: none;
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  font-size: 9px;
  font-weight: 700;
}
.drop {
  position: absolute;
  left: 10px;
  right: 10px;
  height: 0;
  border-top: 2.5px solid var(--iris);
  pointer-events: none;
}
.drop::before {
  content: '';
  position: absolute;
  left: -4px;
  top: -5.5px;
  width: 6px;
  height: 6px;
  border: 1.5px solid var(--iris);
  border-radius: 50%;
  background: var(--surface);
}
.empty {
  padding: 10px 8px;
  color: var(--muted);
}
footer {
  border-top: 1px solid var(--line);
  padding: 8px 14px 10px;
}
.hint {
  margin: 0;
  color: var(--muted);
  font-size: 11.5px;
}
</style>
