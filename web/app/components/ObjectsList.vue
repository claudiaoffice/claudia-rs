<script setup lang="ts">
// The Objects here list (E10.33, D1742, D1744): the objects that lie at a spot, front first, a group counted once and
// opened as a row of its own. Dragging a row, or Alt+↑ ↓ on it, changes the order; a line shows where it lands, and the
// page draws the new order while the line is there (`preview`), so nothing is sent before the row is let go. It knows
// nothing of slides: the page gives it the rows and does what it asks, so a sheet or a text can show it too.
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { movedRow } from '~/lib/objects-list'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

/** A row as shown: the object's name and kind, whether it is a group and open, and who holds it, if a colleague does. */
export interface ObjectsListRow {
  id: string
  stack: string
  depth: number
  group: boolean
  open: boolean
  name: string
  /** The object's kind (`shape`, `group`, …) and what it is called. */
  kind: string
  kindLabel: string
  heldBy: { user: string; color: string } | null
}

const props = defineProps<{
  x: number
  y: number
  rows: ObjectsListRow[]
  /** The rows are what lies at a spot (false), or the whole slide (true). */
  whole: boolean
  /** How many objects the whole slide has, for the switch. */
  wholeCount: number
  /** The row that has the focus when the list opens. */
  focus: string | null
  readOnly: boolean
  /** What a screen reader is told after a move ("Middle, 1 of 3 from the front"). */
  said: string
}>()
const emit = defineEmits<{
  close: []
  select: [id: string]
  menu: [ids: string[], x: number, y: number]
  point: [id: string | null]
  preview: [stack: string, ids: string[] | null]
  commit: [stack: string, ids: string[], moved: string]
  open: [id: string]
  whole: []
}>()

const list = ref<HTMLElement | null>(null)
const focused = ref<string | null>(props.rows.some((r) => r.id === props.focus) ? props.focus : (props.rows[0]?.id ?? null))
const chosen = ref<string[]>([])

const top = computed(() => props.rows.filter((r) => r.depth === 0).length)
const title = computed(() =>
  props.whole ? t('{count} objects on this slide', { count: top.value }) : top.value === 1 ? t('One object here') : t('{count} objects here', { count: top.value }),
)

/** The rows of the same stack as `row`, in their order: what a row may be moved among. */
function siblings(row: ObjectsListRow): ObjectsListRow[] {
  return props.rows.filter((r) => r.stack === row.stack)
}
const rowOf = (id: string | null) => props.rows.find((r) => r.id === id) ?? null
const movable = (row: ObjectsListRow) => !props.readOnly && !row.heldBy

function focusRow(id: string | null) {
  if (!id) return
  focused.value = id
  emit('point', id)
  void nextTick(() => list.value?.querySelector<HTMLElement>(`[data-row="${CSS.escape(id)}"]`)?.focus())
}
onMounted(() => focusRow(focused.value))
// the rows change under the list (a move came back, a group was opened): the focus stays on its object, also where
// the row was moved in the page, which takes the focus away from it
watch(
  () => props.rows.map((r) => r.id).join(' '),
  () => {
    if (!rowOf(focused.value)) focused.value = props.rows[0]?.id ?? null
    const lost = document.activeElement === document.body || !!list.value?.contains(document.activeElement)
    if (lost) void nextTick(() => list.value?.querySelector<HTMLElement>(`[data-row="${CSS.escape(focused.value ?? '')}"]`)?.focus())
  },
)

// ------------------------------------------------------------------------------ dragging a row (D1742)
interface Drag {
  row: ObjectsListRow
  startY: number
  moving: boolean
  /** Before which sibling it would land (their count: at the end), and the order that gives. */
  before: number
  order: string[]
}
const drag = ref<Drag | null>(null)
const RAISE = 4 // px a press moves before it is a drag

function onRowDown(event: PointerEvent, row: ObjectsListRow) {
  if (event.button !== 0) return
  focusRow(row.id)
  if (event.ctrlKey || event.metaKey || event.shiftKey) return void choose(row.id, event.shiftKey)
  drag.value = { row, startY: event.clientY, moving: false, before: -1, order: siblings(row).map((r) => r.id) }
  ;(event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId)
}
function onRowMove(event: PointerEvent) {
  const d = drag.value
  if (!d) return
  if (!d.moving) {
    if (Math.abs(event.clientY - d.startY) < RAISE) return
    if (!movable(d.row)) return // a row a colleague holds can be passed, not moved: it stays a press
    d.moving = true
  }
  const others = siblings(d.row)
  let before = others.length
  for (const [i, r] of others.entries()) {
    const box = list.value?.querySelector(`[data-row="${CSS.escape(r.id)}"]`)?.getBoundingClientRect()
    if (box && event.clientY < box.top + box.height / 2) {
      before = i
      break
    }
  }
  if (before === d.before) return
  d.before = before
  d.order = movedRow(others.map((r) => r.id), d.row.id, before)
  emit('preview', d.row.stack, d.order)
}
function onRowUp(row: ObjectsListRow) {
  const d = drag.value
  drag.value = null
  if (!d) return
  if (!d.moving) return void emit('select', row.id) // a press without a drag: that object, and the list closes
  emit('preview', d.row.stack, null)
  if (d.order.join(' ') !== siblings(d.row).map((r) => r.id).join(' ')) emit('commit', d.row.stack, d.order, d.row.id)
}
/** Esc while dragging: everything as it was, and the list stays. */
function cancelDrag(): boolean {
  const d = drag.value
  if (!d?.moving) return false
  drag.value = null
  emit('preview', d.row.stack, null)
  return true
}
/** Where the line is drawn: above the sibling it would land before, or below the last one. */
const lineAt = computed(() => {
  const d = drag.value
  if (!d?.moving || d.before < 0) return null
  const others = siblings(d.row)
  const target = others[d.before] ?? others.at(-1)
  return target ? { id: target.id, below: d.before >= others.length } : null
})

// ------------------------------------------------------------------------------ the keyboard (D1744)
function choose(id: string, range = false) {
  const now = chosen.value
  if (range && focused.value) {
    const ids = props.rows.map((r) => r.id)
    const [a, b] = [ids.indexOf(focused.value), ids.indexOf(id)].sort((x, y) => x - y)
    chosen.value = [...new Set([...now, ...ids.slice(a, b! + 1)])]
  } else chosen.value = now.includes(id) ? now.filter((x) => x !== id) : [...now, id]
}
function step(by: number, extend: boolean) {
  const ids = props.rows.map((r) => r.id)
  const next = ids[Math.max(0, Math.min(ids.length - 1, ids.indexOf(focused.value ?? '') + by))]
  if (!next) return
  if (extend) choose(next, true)
  focusRow(next)
}
function restackBy(row: ObjectsListRow, by: -1 | 1) {
  if (!movable(row)) return
  const order = siblings(row).map((r) => r.id)
  const at = order.indexOf(row.id)
  if (at + by < 0 || at + by >= order.length) return
  emit('commit', row.stack, movedRow(order, row.id, by < 0 ? at - 1 : at + 2), row.id)
}
function onKey(event: KeyboardEvent) {
  const row = rowOf(focused.value)
  if (!row) return
  const handled = () => {
    event.preventDefault()
    event.stopPropagation()
  }
  if ((event.key === 'F10' && event.shiftKey) || event.key === 'ContextMenu') {
    handled()
    const box = list.value?.querySelector(`[data-row="${CSS.escape(row.id)}"]`)?.getBoundingClientRect()
    return emit('menu', chosen.value.includes(row.id) ? [...chosen.value] : [row.id], box?.right ?? props.x, box?.top ?? props.y)
  }
  switch (event.key) {
    case 'ArrowUp':
    case 'ArrowDown': {
      handled()
      const by = event.key === 'ArrowUp' ? -1 : 1
      return event.altKey ? restackBy(row, by) : step(by, event.shiftKey)
    }
    case 'Home':
    case 'End':
      handled()
      return focusRow((event.key === 'Home' ? props.rows[0] : props.rows.at(-1))?.id ?? null)
    case 'ArrowRight':
      handled()
      if (row.group && !row.open) emit('open', row.id)
      else if (row.group) focusRow(props.rows[props.rows.indexOf(row) + 1]?.id ?? null)
      return
    case 'ArrowLeft':
      handled()
      if (row.group && row.open) return emit('open', row.id)
      return focusRow(row.depth > 0 ? row.stack : null)
    case 'Enter':
      handled()
      return emit('select', row.id)
    case ' ':
      handled()
      return choose(row.id)
  }
}

function onRowMenu(event: MouseEvent, row: ObjectsListRow) {
  event.preventDefault()
  focusRow(row.id)
  emit('menu', chosen.value.includes(row.id) ? [...chosen.value] : [row.id], event.clientX, event.clientY)
}
</script>

<template>
  <Popover :x="x" :y="y" :width="300" :label="t('Objects here')" :keep-on-escape="cancelDrag" @close="emit('close')">
    <div class="objects-list" data-testid="objects-list" @pointerleave="drag ? undefined : emit('point', null)">
      <p class="head"><strong>{{ title }}</strong><span>{{ readOnly ? t('Front first') : t('Front first · drag to reorder · right press for the menu') }}</span></p>
      <p class="end">{{ t('front') }}</p>
      <ul ref="list" role="tree" :aria-label="title" aria-multiselectable="true" @keydown="onKey">
        <li
          v-for="row in rows"
          :key="row.id"
          role="treeitem"
          :data-row="row.id"
          :data-testid="`row-${row.id}`"
          :aria-level="row.depth + 1"
          :aria-expanded="row.group ? row.open : undefined"
          :aria-selected="chosen.includes(row.id)"
          :aria-label="row.heldBy ? t('{name}, {kind}, held by {user}', { name: row.name, kind: row.kindLabel, user: row.heldBy.user }) : t('{name}, {kind}', { name: row.name, kind: row.kindLabel })"
          :tabindex="focused === row.id ? 0 : -1"
          class="row"
          :class="{ chosen: chosen.includes(row.id), focused: focused === row.id, dragged: drag?.moving && drag.row.id === row.id, held: !!row.heldBy, line: lineAt?.id === row.id && !lineAt.below, 'line-below': lineAt?.id === row.id && lineAt.below }"
          :style="{ paddingLeft: `${6 + row.depth * 18}px` }"
          @pointerdown="onRowDown($event, row)"
          @pointermove="onRowMove"
          @pointerup="onRowUp(row)"
          @pointerenter="drag ? undefined : emit('point', row.id)"
          @contextmenu="onRowMenu($event, row)"
        >
          <span class="grip" aria-hidden="true">{{ movable(row) ? '⠿' : '' }}</span>
          <button v-if="row.group" type="button" class="twist" tabindex="-1" :aria-label="row.open ? t('Close the group') : t('Open the group')" @pointerdown.stop @click="emit('open', row.id)">{{ row.open ? '▾' : '▸' }}</button>
          <span class="glyph" :class="`kind-${row.kind}`" aria-hidden="true" />
          <span class="name">{{ row.name }}</span>
          <span v-if="row.heldBy" class="holder"><span class="dot" :style="{ background: row.heldBy.color }" />{{ t('held by {user}', { user: row.heldBy.user }) }}</span>
          <span v-else class="kind">{{ row.kindLabel }}</span>
        </li>
      </ul>
      <p class="end">{{ t('back') }}</p>
      <label class="whole"><input type="checkbox" role="switch" :checked="whole" @change="emit('whole')" >{{ t('Show the whole slide ({count})', { count: wholeCount }) }}</label>
      <p class="sr" role="status" aria-live="polite">{{ said }}</p>
    </div>
  </Popover>
</template>

<style scoped>
.head {
  display: grid;
  gap: 2px;
  margin: 4px 6px 8px;
}
.head span {
  color: var(--muted);
  font-size: 12px;
}
.end {
  margin: 4px 6px;
  font: 600 10px var(--font-ui);
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--muted);
}
ul {
  list-style: none;
  margin: 0;
  padding: 0;
}
.row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 34px;
  padding-right: 8px;
  border-radius: 6px;
  cursor: grab;
  user-select: none;
  touch-action: none;
}
.row.held {
  cursor: default;
}
.row:hover,
.row.focused {
  background: var(--mist);
  color: var(--ink); /* `--mist` stays light in dark mode, as in ContextMenu.vue */
}
.row:focus-visible {
  outline: 2px solid var(--iris); /* 5.9:1 on white (1.4.11) */
  outline-offset: -2px;
}
.row.chosen {
  box-shadow: inset 3px 0 0 var(--iris);
}
.row.dragged {
  opacity: 0.5;
}
.row.line::before,
.row.line-below::after {
  content: '';
  position: absolute;
  left: 4px;
  right: 4px;
  height: 2px;
  background: var(--iris);
}
.row.line::before {
  top: -1px;
}
.row.line-below::after {
  bottom: -1px;
}
.grip {
  width: 10px;
  color: var(--muted);
}
.twist {
  border: 0;
  background: transparent;
  padding: 0 2px;
  color: inherit;
}
.glyph {
  width: 22px;
  height: 16px;
  border: 1.5px solid var(--iris);
  border-radius: 3px;
  flex: none;
}
.glyph.kind-group {
  border-style: dashed;
}
.name {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.kind,
.holder {
  color: var(--muted);
  font-size: 12px;
}
.dot {
  display: inline-block;
  width: 8px;
  height: 8px;
  margin-right: 4px;
  border-radius: 50%;
}
.whole {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 8px 6px 4px;
  font-size: 13px;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
