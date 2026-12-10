<script setup lang="ts">
// The Objects here list (E10.33, D1742, D1744): the objects that lie at a spot, front first, a group counted once and
// opened as a row of its own. Dragging a row, or Alt+↑ ↓ on it, changes the order; a line shows where it lands, and the
// page draws the new order while the line is there (`preview`), so nothing is sent before the row is let go. It knows
// nothing of slides: the page gives it the rows and does what it asks, so a sheet or a text can show it too.
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { movedRow } from '~/lib/objects-list'
import { chordOf, matches } from '~/lib/shortcuts'
import { useI18n } from '~/lib/i18n'
import NameField from '~/components/document/NameField.vue'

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
  /** What a drop on the row the dragged row rests on would make: "Group 1", or "Add to Group 1" (D1750). */
  formingLabel: string
  /** Give an object another name, from its row (D1752); false where the server refused it. */
  rename: (id: string, name: string) => Promise<boolean>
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
  /** The dragged row rests on another row: what a drop would make is shown (null: no longer). */
  forming: [dragged: string | null, target: string | null]
  drop: [dragged: string, target: string]
  takeOut: [id: string]
  group: [ids: string[]]
  ungroup: [id: string]
  /** A name field was left empty: the old name stays. */
  empty: []
}>()

const list = ref<HTMLElement | null>(null)
/** The name field of each row, to open it by F2 or from the row before (Tab, D1752). */
const names: Record<string, InstanceType<typeof NameField> | null> = {}
/** May the person change this row: move it, name it? Not a viewer, and not a row a colleague holds. */
const changeable = (row: ObjectsListRow) => !props.readOnly && !row.heldBy
/** Tab in a row's name field saved it: the next row whose name may change opens its field. */
function nameNext(row: ObjectsListRow) {
  const later = props.rows.slice(props.rows.indexOf(row) + 1).find(changeable)
  if (!later) return focusRow(row.id)
  focused.value = later.id
  names[later.id]?.open()
}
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

// ------------------------------------------------------------------------------ dragging a row (D1742, D1750)
/** A line moves the row; resting on the middle of another row forms a group, which a drop makes; dragged left out of
 * its group's rows, a member is taken out. */
type Mode = 'line' | 'forming' | 'out'
interface Drag {
  row: ObjectsListRow
  startX: number
  startY: number
  moving: boolean
  mode: Mode
  /** Before which sibling it would land (their count: at the end), and the order that gives. */
  before: number
  order: string[]
  /** The row it rests on, or will once the pointer has rested there long enough. */
  target: string | null
}
const drag = ref<Drag | null>(null)
const RAISE = 4 // px a press moves before it is a drag
const EDGE = 8 // px at the top and the bottom of a row where a drop is a move, whatever else (D1750)
const REST = 300 // ms the pointer rests in the middle of a row before a group forms there (D1750)
const OUT = 24 // px a member is dragged to the left of where it was pressed, to be taken out of its group
let resting: ReturnType<typeof setTimeout> | undefined

const boxOf = (id: string) => list.value?.querySelector(`[data-row="${CSS.escape(id)}"]`)?.getBoundingClientRect()
/** The rows of the groups `id` lies in, inner first: what it cannot be dropped on, nor they on it. */
function around(row: ObjectsListRow): Set<string> {
  const out = new Set<string>()
  for (let r: ObjectsListRow | null = row; r && r.depth > 0; r = rowOf(r.stack)) out.add(r.stack)
  return out
}
/** Whether a drop of `d` on the middle of `target` makes or joins a group (D1750): a row of its own stack, or a
 * member of a group of its own stack; never a row a colleague holds, nor one it lies in or that lies in it. */
function droppable(d: ObjectsListRow, target: ObjectsListRow): boolean {
  if (target.id === d.id || target.heldBy || props.readOnly) return false
  if (around(target).has(d.id) || around(d).has(target.id)) return false
  return target.stack === d.stack || rowOf(target.stack)?.stack === d.stack
}

function onRowDown(event: PointerEvent, row: ObjectsListRow) {
  if (event.button !== 0) return
  focusRow(row.id)
  if (event.ctrlKey || event.metaKey || event.shiftKey) return void choose(row.id, event.shiftKey)
  const order = siblings(row).map((r) => r.id)
  drag.value = { row, startX: event.clientX, startY: event.clientY, moving: false, mode: 'line', before: -1, order, target: null }
  ;(event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId)
}
function setMode(d: Drag, mode: Mode, target: string | null = null) {
  clearTimeout(resting)
  const was = d.mode === 'forming' ? d.target : null
  d.mode = mode
  d.target = target
  if (was && (mode !== 'forming' || target !== was)) emit('forming', null, null)
}
function onRowMove(event: PointerEvent) {
  const d = drag.value
  if (!d) return
  if (!d.moving) {
    if (Math.abs(event.clientY - d.startY) < RAISE && Math.abs(event.clientX - d.startX) < RAISE) return
    if (!changeable(d.row)) return // a row a colleague holds can be passed, not moved: it stays a press
    d.moving = true
  }
  // dragged to the left, a member leaves its group: the line shows it below the group's rows
  if (d.row.depth > 0 && event.clientX < d.startX - OUT) {
    if (d.mode !== 'out') {
      setMode(d, 'out')
      emit('preview', d.row.stack, null)
    }
    return
  }
  if (d.mode === 'out') setMode(d, 'line')
  // a group forming stays while the pointer is in its frame (the target, the docked row and the new group's row)
  if (d.mode === 'forming') {
    const head = list.value?.querySelector('.forming-head')?.getBoundingClientRect()
    const foot = list.value?.querySelector('.forming-foot')?.getBoundingClientRect()
    if (head && foot && event.clientY >= head.top && event.clientY <= foot.bottom) return
    setMode(d, 'line')
  }
  const over = props.rows.find((r) => {
    const box = boxOf(r.id)
    return box && event.clientY >= box.top + EDGE && event.clientY <= box.bottom - EDGE
  })
  if (over && droppable(d.row, over)) {
    if (d.target !== over.id) {
      setMode(d, 'line', over.id)
      resting = setTimeout(() => {
        if (drag.value !== d || d.target !== over.id) return
        d.mode = 'forming'
        emit('preview', d.row.stack, null)
        emit('forming', d.row.id, over.id)
      }, REST)
    }
  } else if (d.target) setMode(d, 'line')
  lineTo(d, event.clientY)
}
/** The line between two rows of the dragged row's stack, and the order it gives, drawn on the slide too. */
function lineTo(d: Drag, y: number) {
  const others = siblings(d.row)
  let before = others.length
  for (const [i, r] of others.entries()) {
    const box = boxOf(r.id)
    if (box && y < box.top + box.height / 2) {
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
  clearTimeout(resting)
  if (!d.moving) return void emit('select', row.id) // a press without a drag: that object, and the list closes
  emit('preview', d.row.stack, null)
  if (d.mode === 'forming' && d.target) {
    emit('forming', null, null)
    return emit('drop', d.row.id, d.target)
  }
  if (d.mode === 'out') return emit('takeOut', d.row.id)
  if (d.order.join(' ') !== siblings(d.row).map((r) => r.id).join(' ')) emit('commit', d.row.stack, d.order, d.row.id)
}
/** Esc while dragging: everything as it was, and the list stays. */
function cancelDrag(): boolean {
  const d = drag.value
  if (!d?.moving) return false
  setMode(d, 'line')
  drag.value = null
  emit('preview', d.row.stack, null)
  return true
}
/** Where the line is drawn: above the sibling it would land before, or below the last one; dragged out of its group,
 * below the group's rows, at the group's indent. */
const lineAt = computed(() => {
  const d = drag.value
  if (!d?.moving || d.mode === 'forming') return null
  if (d.mode === 'out') {
    const at = props.rows.findIndex((r) => r.id === d.row.stack)
    let last = at
    while (props.rows[last + 1] && props.rows[last + 1]!.depth > props.rows[at]!.depth) last++
    return props.rows[last] ? { id: props.rows[last]!.id, below: true, depth: props.rows[at]!.depth } : null
  }
  if (d.before < 0) return null
  const others = siblings(d.row)
  const target = others[d.before] ?? others.at(-1)
  return target ? { id: target.id, below: d.before >= others.length, depth: target.depth } : null
})
/** The row a group forms on, while it does. */
const formingOn = computed(() => (drag.value?.mode === 'forming' ? drag.value.target : null))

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
  if (!changeable(row)) return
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
  // Group and Ungroup by their own keys, for the rows chosen (or the one focused): the list's way without a pointer
  if (!props.readOnly && matches(chordOf('format.group'), event)) {
    handled()
    const ids = chosen.value.length ? [...chosen.value] : [row.id]
    if (ids.length > 1) emit('group', ids)
    return
  }
  if (!props.readOnly && row.group && matches(chordOf('format.ungroup'), event)) {
    handled()
    return emit('ungroup', row.id)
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
    case 'F2': // in a list F2 renames; on the slide it stays Edit text (D561, D1752)
      handled()
      return names[row.id]?.open()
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
        <template v-for="row in rows" :key="row.id">
          <!-- the group a drop would make, over the row it forms on (D1750) -->
          <li v-if="formingOn === row.id" class="forming forming-head" data-testid="forming-row" role="none" aria-hidden="true">
            <span class="glyph kind-group" />
            <span class="name">{{ formingLabel }}</span>
          </li>
          <li
            role="treeitem"
            :data-row="row.id"
            :data-testid="`row-${row.id}`"
            :aria-level="row.depth + 1"
            :aria-expanded="row.group ? row.open : undefined"
            :aria-selected="chosen.includes(row.id)"
            :aria-label="row.heldBy ? t('{name}, {kind}, held by {user}', { name: row.name, kind: row.kindLabel, user: row.heldBy.user }) : t('{name}, {kind}', { name: row.name, kind: row.kindLabel })"
            :tabindex="focused === row.id ? 0 : -1"
            class="row"
            :class="{ chosen: chosen.includes(row.id), focused: focused === row.id, dragged: drag?.moving && drag.row.id === row.id, held: !!row.heldBy, line: lineAt?.id === row.id && !lineAt.below, 'line-below': lineAt?.id === row.id && lineAt.below, forming: formingOn === row.id }"
            :style="{ paddingLeft: `${6 + row.depth * 18}px`, '--line-indent': `${4 + (lineAt?.depth ?? row.depth) * 18}px` }"
            @pointerdown="onRowDown($event, row)"
            @pointermove="onRowMove"
            @pointerup="onRowUp(row)"
            @pointerenter="drag ? undefined : emit('point', row.id)"
            @contextmenu="onRowMenu($event, row)"
          >
            <span class="grip" aria-hidden="true">{{ changeable(row) ? '⠿' : '' }}</span>
            <button v-if="row.group" type="button" class="twist" tabindex="-1" :aria-label="row.open ? t('Close the group') : t('Open the group')" @pointerdown.stop @click="emit('open', row.id)">{{ row.open ? '▾' : '▸' }}</button>
            <span class="glyph" :class="`kind-${row.kind}`" aria-hidden="true" />
            <NameField
              :ref="(el) => (names[row.id] = el as InstanceType<typeof NameField> | null)"
              class="name"
              :name="row.name"
              :editable="changeable(row)"
              :held-by="row.heldBy?.user ?? null"
              :rename="(name) => rename(row.id, name)"
              @next="nameNext(row)"
              @empty="emit('empty')"
              @editing="(open) => !open && focusRow(row.id)"
            />
            <span v-if="row.heldBy" class="holder"><span class="dot" :style="{ background: row.heldBy.color }" />{{ t('held by {user}', { user: row.heldBy.user }) }}</span>
            <span v-else class="kind">{{ row.kindLabel }}</span>
          </li>
          <!-- the dragged row, docked in the frame -->
          <li v-if="formingOn === row.id && drag" class="forming forming-foot" data-testid="docked-row" role="none" aria-hidden="true" :style="{ paddingLeft: `${6 + row.depth * 18}px` }">
            <span class="grip" />
            <span class="glyph" :class="`kind-${drag.row.kind}`" />
            <span class="name">{{ drag.row.name }}</span>
          </li>
        </template>
      </ul>
      <p class="end">{{ t('back') }}</p>
      <label class="whole"><input type="checkbox" role="switch" :checked="whole" @change="emit('whole')" >{{ t('Show the whole slide ({count})', { count: wholeCount }) }}</label>
      <p class="sr" role="status" aria-live="polite">{{ formingOn && drag ? t('{label}: {a} and {b}', { label: formingLabel, a: rowOf(formingOn)?.name ?? '', b: drag.row.name }) : said }}</p>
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
  left: var(--line-indent, 4px);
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
/* a group forming: the new group's row, the row it forms on and the docked row, framed by a dashed line (D1750) */
.forming {
  border: 1.5px dashed var(--iris);
  border-block: 0;
  border-radius: 0;
  background: var(--mist);
  color: var(--ink);
}
.forming-head,
.forming-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 30px;
  padding-right: 8px;
}
.forming-head {
  border-top: 1.5px dashed var(--iris);
  border-radius: 6px 6px 0 0;
  padding-left: 6px;
  font-weight: 600;
}
.forming-foot {
  border-bottom: 1.5px dashed var(--iris);
  border-radius: 0 0 6px 6px;
  opacity: 0.8;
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
