<script setup lang="ts">
// The floating objects of a sheet (pictures, charts, containers), drawn over its cells: selecting one (which locks it,
// D1223), what colleagues have selected, the press, drag, handles and turn handle (`object-interaction.ts`, D1221, the
// same in all three apps), Format ▸ Rotate, the object's own menu and its clipboard (D1225, D1229), and writing in a
// container (D560). `SheetGrid.vue` draws the cells around it and passes the keys and the right button on to it.
//
// The objects lie in the grid's sticky stage, between the cells and the headers; the root takes no room of its own
// (`display: contents`). Its popovers (Rotate By…, the object menu) are teleported to `popovers`, outside the stage,
// so that a press in them is not taken for a press on the cells.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import { containerView } from '~/lib/containers'
import { cycleObject, objectName, spoken } from '~/lib/descriptions'
import { CORNERS, HANDLES, turnCss, type Handle } from '~/lib/geometry'
import { COL_HEADER_HEIGHT as HH, ROW_HEADER_WIDTH as HW, type GridGeometry } from '~/lib/grid-geometry'
import { useI18n } from '~/lib/i18n'
import { imageDataUrl } from '~/lib/images'
import { DEFAULT_COL_WIDTH as W, DEFAULT_ROW_HEIGHT as H, lineStart } from '~/lib/line-sizes'
import { joinedMenus, type ContextMenuOf } from '~/lib/menus/assemble'
import { nameTagInside } from '~/lib/name-tag'
import { pictureOf as clippedImport, useObjectClipboard } from '~/lib/object-clipboard'
import { useObjectInteraction } from '~/lib/object-interaction'
import { useObjectTurning } from '~/lib/object-turning'
import { pointer } from '~/lib/objects'
import { colorOf } from '~/lib/people'
import { bounds, type Sel } from '~/lib/selection'
import type { Session, SheetObject } from '~/lib/session'
import { nearestLine, stepFor } from '~/lib/sheet-object-host'
import { canTurn } from '~/lib/turning'
import type { MenuItem } from './MenuBar.vue'

const props = defineProps<{
  session: Session
  sheet: string
  /** The selected cells: a pasted picture goes to the first of them. */
  sel: Sel
  /** A cell is being typed in: a press on an object ends that first. */
  editing: boolean
  grid: GridGeometry
  scroll: { left: number; top: number }
  /** The replay tint of an object (D551), as a class. */
  tintOf: (id: string) => string | null | undefined
  menuOf: ContextMenuOf
  /** Where the popovers go: in the grid, outside its stage. */
  popovers: HTMLElement | null
}>()

const emit = defineEmits<{
  /** A press on an object ends the typing in a cell, keeping what was typed. */
  commit: []
  /** The keys go back to the grid (after a press, a popover, writing in a container). */
  focus: []
  /** Bring this box of the sheet (pixels from the first cell) into view, its top left corner first. */
  reveal: [box: { x: number; y: number; w: number; h: number }]
  describe: []
  'style-menu': [at: { x: number; y: number }]
  'move-to-slide': [object: string]
  'change-chart': [object: string]
}>()

/** The object selected on this sheet. Selecting it locks it, as in the other apps (D1223): a colleague who has it locked
 * keeps it, and the person is told; letting go shows the others my cells again. */
const selectedObject = defineModel<string | null>('selected', { required: true })

const state = props.session.state
const { t } = useI18n()
const root = ref<HTMLElement | null>(null)
const objectEl = (id: string) => root.value?.querySelector(`[data-object="${CSS.escape(id)}"]`) ?? null

watch(selectedObject, async (id) => {
  if (!(await props.session.lockObject(id, props.sheet)) && selectedObject.value === id) selectedObject.value = null
})
/** Another sheet shown, or the grid gone: the object of this one is let go of. */
watch(
  () => props.sheet,
  () => (selectedObject.value = null),
)
onBeforeUnmount(() => {
  if (selectedObject.value !== null) void props.session.lockObject(null)
})

const objects = computed(() => props.session.sheetObjects(props.sheet))
/** A selected object that somebody removed is no longer selected, nor locked. */
watch(objects, (list, before) => {
  const id = selectedObject.value
  if (id !== null && before.some((o) => o.id === id) && !list.some((o) => o.id === id)) selectedObject.value = null
})
/** What colleagues have selected on this sheet (D1223), and the object each is on. */
const others = computed(() =>
  props.session.selectedByOthers(props.sheet).flatMap((other) => {
    const object = props.session.sheetObject(other.id)
    return object ? [{ other, object }] : []
  }),
)

// ------------------------------------------------------------------------------ where an object is drawn
const colStart = (col: number) => lineStart(props.grid.colTable.value, W, col)
const rowStart = (row: number) => lineStart(props.grid.rowTable.value, H, row)
/** The frame an object is drawn in: the preview of the gesture under way, else its own (sheet pixels from the first cell,
 * without the headers or the scroll). */
function frameOf(o: SheetObject) {
  return interaction.frameOf(o.id) ?? { x: colStart(o.anchor.col), y: rowStart(o.anchor.row), w: o.w, h: o.h }
}
/** The angle an object is drawn at: the turn being tried by the handle, else its own. */
const turnOf = (o: SheetObject) => interaction.rotationOf(o.id) ?? o.rotation
function boxStyle(f: { x: number; y: number; w: number; h: number }, turn: number) {
  return { left: `${HW + f.x - props.scroll.left}px`, top: `${HH + f.y - props.scroll.top}px`, width: `${f.w}px`, height: `${f.h}px`, ...turnCss(turn) }
}
const objectStyle = (o: SheetObject) => boxStyle(frameOf(o), turnOf(o))
/** A colleague's selection of an object: the object's box, with her name inside its top edge where above it would be
 * under the column letters (UX-86). */
function otherStyle(o: SheetObject) {
  const inside = nameTagInside(frameOf(o).y - props.scroll.top)
  return inside === null ? objectStyle(o) : { ...objectStyle(o), '--tag-top': `${inside}px` }
}
/** What a screen reader reads an object by: its own name, its description as its description (UX-126). */
const read = (o: SheetObject) => spoken(o, props.session.nameOf(o.id) ?? o.name, objectName(o))
const nameOf = (o: SheetObject) => read(o).name

/** Step the selection through the floating objects from the keyboard (Ctrl+Alt+PageDown / PageUp), keeping it in view. */
function stepObject(step: 1 | -1) {
  const id = cycleObject(objects.value.map((o) => o.id).reverse(), selectedObject.value, step) // front first (D1740)
  selectedObject.value = id
  if (id !== null) void nextTick(() => objectEl(id)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }))
}
/** Select an object and bring it into view, as much of it as the grid has room for, its top left corner first. */
function showObject(id: string) {
  const o = props.session.sheetObject(id)
  if (o) emit('reveal', frameOf(o))
  selectedObject.value = id
}

// ------------------------------------------------------------------------------ containers and pictures
/** What a container shows (D560), and the one whose text is being written, which has an editor of its own. */
const faceOf = (o: SheetObject) => containerView(state, o, imageDataUrl)
const containerEditing = ref<string | null>(null)
function beginContainerEdit(o: SheetObject | undefined) {
  if (!o || o.kind !== 'container' || containerEditing.value) return
  if (state.me.role === 'viewer') return props.session.tellLookOnly()
  selectedObject.value = o.id
  containerEditing.value = o.id
}
async function commitContainer(o: SheetObject, text: string) {
  containerEditing.value = null
  emit('focus')
  const definition = pointer(o, 'container')
  if (definition) await props.session.setContainerSource(definition, text)
}
function cancelContainer() {
  containerEditing.value = null
  emit('focus')
}
function pictureSrc(o: SheetObject): string | null {
  const image = pointer(o, 'image')
  const asset = image ? state.images[image] : null
  return asset ? imageDataUrl(asset) : null
}

// ------------------------------------------------------------------------------ the pointer: select, drag, size, turn (D1221)
/** A pointer position as a point of the sheet: pixels from the first cell, without the headers or the scroll. */
function toSheet(event: { clientX: number; clientY: number }) {
  const box = root.value?.closest('.stage')?.getBoundingClientRect()
  return { x: event.clientX - (box?.left ?? 0) - HW + props.scroll.left, y: event.clientY - (box?.top ?? 0) - HH + props.scroll.top }
}
/** The cell an object's top-left corner at (x, y) belongs to: the nearest one. */
const cornerCell = (px: number, py: number) => ({ row: nearestLine(props.grid.rowTable.value, H, py, VIEW_ROWS), col: nearestLine(props.grid.colTable.value, W, px, VIEW_COLS) })
const readonlyHere = () => state.me.role === 'viewer'
/** A picture keeps its own proportions; the server refuses another size (`claudia_core.ObjectModel._check_size`). */
function aspectOf(o: SheetObject): number | null {
  const image = pointer(o, 'image')
  const asset = image ? state.images[image] : null
  return asset ? asset.width / asset.height : null
}

/** What a press and a drag do is `lib/object-interaction.ts`'s, the same in all three apps; this is what computes tells it
 * about its sheet. A move is a new anchor cell, a resize is a size (and the cell, when a top or left handle was used). */
const interaction = useObjectInteraction({
  get bounds() {
    return { w: colStart(VIEW_COLS), h: rowStart(VIEW_ROWS) }
  },
  scale: 1,
  get readonly() {
    return readonlyHere()
  },
  tellLookOnly: () => props.session.tellLookOnly(), // a viewer's drag (UX-69)
  toUnits: toSheet,
  subject(id) {
    const o = props.session.sheetObject(id)
    return o ? { id, frame: frameOf(o), rotation: o.rotation, aspect: aspectOf(o), grid: null } : null
  },
  async commit(change) {
    const o = props.session.sheetObject(change.id)
    if (!o) return
    const start = { x: colStart(o.anchor.col), y: rowStart(o.anchor.row), w: o.w, h: o.h }
    const step = stepFor(change, { start, anchor: { row: o.anchor.row, col: o.anchor.col }, cellAt: cornerCell })
    if (!step) return
    if (step.kind === 'move') return props.session.moveObject(o.id, step.row, step.col)
    if (step.kind === 'resize') return props.session.resizeObject(o.id, { row: step.row, col: step.col, w: step.w, h: step.h })
    return props.session.rotateObject(o.id, step.rotation)
  },
})
const { rotatePreview } = interaction
const selected = computed(() => props.session.sheetObject(selectedObject.value) ?? null)
const selectedBox = computed(() => (selected.value ? frameOf(selected.value) : null))
const selectedTurn = computed(() => (selected.value ? turnOf(selected.value) : 0))
/** Does object `id` turn at all (a chart does not)? */
function turnsHere(id: string): boolean {
  const o = props.session.sheetObject(id)
  return !!o && canTurn(o.kind)
}
/** May the turn handle of object `id` be used now? */
const handleTurns = (id: string) => turnsHere(id) && !readonlyHere() && !containerEditing.value
const turnable = computed(() => !!selected.value && handleTurns(selected.value.id))
const handles = computed<Handle[]>(() => (!selected.value || readonlyHere() || containerEditing.value ? [] : aspectOf(selected.value) !== null ? CORNERS : HANDLES))
/** The turn handle would be under the column letters at the top: it goes below the object instead. */
const handleBelow = computed(() => !!selectedBox.value && HH + selectedBox.value.y - props.scroll.top < HH + 44)
const mineStyle = computed(() => (selectedBox.value ? boxStyle(selectedBox.value, selectedTurn.value) : {}))

/** The press is the object's: it is selected, nothing below it (a cell, a header) gets it, and dragging moves it. `mousedown`
 * is stopped as well, since the grid's own cell selection listens to that one. */
function onObjectDown(event: PointerEvent, o: SheetObject) {
  if (event.button !== 0) return // another button only selects (its menu is `openMenu`, from the grid's context menu)
  event.stopPropagation()
  if (props.editing) emit('commit')
  emit('focus') // so Delete and Esc reach the grid's keys even if the focus was elsewhere
  selectedObject.value = o.id
  if (containerEditing.value === o.id) return // (a viewer's drag goes on: it is told, and changes nothing)
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(o.id, 'move', event)
}
function onHandleDown(event: PointerEvent, handle: Handle) {
  const o = selected.value
  if (!o || event.button !== 0) return
  event.stopPropagation()
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(o.id, handle, event)
}
/** The release: one change is sent, and what was tried stays on screen until the answer is in. */
async function onPointerUp() {
  turning.sayReleased(await interaction.release())
}

/** Turning the selected object: its handle, Format ▸ Rotate and Rotate By… (`lib/object-turning.ts`, the same in all
 * three apps). Rotate By…'s angles are previews on the sheet until Done. */
const turning = useObjectTurning(
  {
    t,
    angleOf: (id) => props.session.sheetObject(id)?.rotation ?? null,
    turns: turnsHere,
    turnable: handleTurns,
    get readonly() {
      return readonlyHere()
    },
    tellLookOnly: () => props.session.tellLookOnly(),
    turn: (id, rotation) => props.session.rotateObject(id, rotation),
    select: (id) => (selectedObject.value = id),
    rectOf: (id) => objectEl(id)?.getBoundingClientRect() ?? null,
    focus: () => emit('focus'),
  },
  interaction,
)
const { rotating, said: turnSaid } = turning
const onTurnDown = (event: PointerEvent) => selected.value && turning.handleDown(event, selected.value.id)
const onTurnKey = (event: KeyboardEvent) => selected.value && turning.handleKey(event, selected.value.id)
/** Format ▸ Rotate ▸ Rotate Right 90° / Rotate Left 90° (D1024, D1232): a quarter turn of the selected object. */
const quarter = (direction: 1 | -1, id: string | null = selectedObject.value) => turning.quarter(direction, id)
const openRotateBy = (id: string | null = selectedObject.value, at?: { x: number; y: number }) => turning.openRotateBy(id, at)

// ------------------------------------------------------------------------------ the keys
const ARROWS: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }

/** The keys of the objects, before the grid's own: Enter or F2 writes in a container, Esc drops a turn being tried or
 * lets go of the object, the arrows move it a cell (five with Shift), Delete removes it. True when the key was theirs;
 * while a container is written in, every key is its editor's. */
function onKey(event: KeyboardEvent): boolean {
  if (containerEditing.value) return true
  const o = selected.value
  const mod = event.ctrlKey || event.metaKey
  const arrow = ARROWS[event.key]
  if ((event.key === 'Enter' || event.key === 'F2') && o?.kind === 'container') {
    event.preventDefault()
    beginContainerEdit(o)
  } else if (event.key === 'Escape' && turning.cancel()) {
    event.preventDefault() // what was being tried is dropped; the object is as it was
  } else if (arrow && o && !mod) {
    event.preventDefault()
    if (!readonlyHere()) nudge(o, arrow, event.shiftKey ? 5 : 1)
  } else if (event.key === 'Escape' && selectedObject.value) {
    event.preventDefault()
    selectedObject.value = null
  } else if ((event.key === 'Delete' || event.key === 'Backspace') && selectedObject.value) {
    event.preventDefault()
    void removeSelected()
  } else return false
  return true
}
/** The arrow keys move an object by whole cells: its anchor is a cell. */
function nudge(o: SheetObject, [down, right]: [number, number], step: number) {
  const row = Math.max(0, Math.min(VIEW_ROWS - 1, o.anchor.row + down * step))
  const col = Math.max(0, Math.min(VIEW_COLS - 1, o.anchor.col + right * step))
  if (row !== o.anchor.row || col !== o.anchor.col) void props.session.moveObject(o.id, row, col)
}

// ------------------------------------------------------------------------------ the object menu and its clipboard (D1225, D1229)
/** A right press on an object, or the menu key with one selected: the object is selected and its own menu opens, where
 * the cell menu (or the browser's) would have. */
const objectMenu = ref<{ x: number; y: number; id: string } | null>(null)
/** Open the menu of object `id`; `byKey` when the menu key asked for it (then it opens at the object). */
function openMenu(event: MouseEvent, id: string, byKey: boolean) {
  event.preventDefault()
  event.stopPropagation()
  if (props.editing) emit('commit')
  selectedObject.value = id
  const rect = objectEl(id)?.getBoundingClientRect()
  objectMenu.value = { id, x: byKey && rect ? rect.left + 24 : event.clientX, y: byKey && rect ? rect.top + 12 : event.clientY }
}
/** The object's menu (D1225) by the definition, run on the object pressed and at the point pressed; a chart on the sheet
 * adds its own (Chart…, D1876, and Move to Slide, D1475). */
const objectItems = computed<MenuItem[]>(() => {
  const at = objectMenu.value
  const o = at ? props.session.sheetObject(at.id) : null
  if (!at || !o) return []
  const items = props.menuOf('object', {
    'format.describe': { run: () => emit('describe') },
    'edit.edit-text': { run: () => beginContainerEdit(o) },
    'format.apply-style': { run: () => emit('style-menu', { x: at.x, y: at.y }) },
    'format.rotate-by': { run: () => openRotateBy(o.id, { x: at.x, y: at.y }) },
    'edit.delete': { run: () => void removeSelected() },
    // only a picture goes onto the clipboard (D1229): the workbook's rule does not say so, so the grid does
    'edit.cut': { run: () => void clip.cut(), notNow: () => pictureOnly(o.kind) },
    'edit.copy': { run: () => void clip.copy(), notNow: () => pictureOnly(o.kind) },
  })
  if (o.kind !== 'chart') return items
  const chart = props.menuOf('chart', {
    'edit.change-chart': { run: () => emit('change-chart', o.id) },
    'edit.move-to-slide': { run: () => emit('move-to-slide', o.id) },
  })
  return joinedMenus(items, chart)
})
function pictureOnly(kind: string): string | null {
  return kind === 'image' ? null : t('Only a picture can be cut or copied.')
}
async function removeSelected() {
  const id = selectedObject.value
  selectedObject.value = null
  if (id) await props.session.removeObject(id)
}

/** Cut, Copy and Paste of a picture (D1229): one module for the three apps; a paste goes to the cell selected. */
const clip = useObjectClipboard({
  selected: () => (selected.value ? { id: selected.value.id, body: selected.value, asset: selected.value.ref ? state.images[selected.value.ref] : undefined } : null),
  readonly: readonlyHere,
  remove: (id) => props.session.removeObject(id),
  add: async (c) => {
    const at = bounds(props.sel)
    const id = await props.session.addImage(clippedImport(c), { row: at.r0, col: at.c0, w: c.w, h: c.h })
    if (id) selectedObject.value = id
  },
})

defineExpose({
  onKey,
  openMenu,
  showObject,
  stepObject,
  quarter,
  openRotateBy,
  /** Paste a picture that was cut or copied (false: there is none, the cells are pasted instead). */
  paste: () => clip.paste(),
  /** Edit Text: write in the object selected, where it holds words (a container). */
  editText: () => beginContainerEdit(props.session.sheetObject(selectedObject.value)),
})
</script>

<template>
  <div ref="root" class="object-layer" @pointermove="interaction.move($event)" @pointerup="onPointerUp" @pointercancel="interaction.cancel()">
    <div
      v-for="o in objects"
      :key="o.id"
      class="object"
      :class="[{ selected: o.id === selectedObject }, tintOf(o.id)]"
      :data-object="o.id"
      :data-thing="o.id"
      :style="objectStyle(o)"
      :role="o.decorative ? 'presentation' : 'img'"
      :aria-label="o.decorative ? undefined : nameOf(o)"
      :aria-describedby="read(o).description ? `described-${o.id}` : undefined"
      :aria-hidden="o.decorative ? 'true' : undefined"
      @pointerdown="onObjectDown($event, o)"
      @mousedown.stop
      @dblclick.stop="beginContainerEdit(o)"
    >
      <span v-if="read(o).description" :id="`described-${o.id}`" class="sr-only">{{ read(o).description }}</span>
      <template v-if="o.kind === 'container' && faceOf(o)">
        <ContainerEditor
          v-if="containerEditing === o.id"
          :text="faceOf(o)!.definition.source"
          :label="faceOf(o)!.label"
          :turn="turnOf(o)"
          @commit="commitContainer(o, $event)"
          @cancel="cancelContainer"
        />
        <ContainerFace v-else :src="faceOf(o)!.src" :status="faceOf(o)!.status" :label="faceOf(o)!.label" />
      </template>
      <ChartView v-else-if="o.kind === 'chart' && o.ref" :session="session" :chart-id="o.ref" :width="o.w" :height="o.h" />
      <img v-else-if="pictureSrc(o)" :src="pictureSrc(o)!" :alt="''" draggable="false" >
    </div>

    <!-- what colleagues have selected: their colour and name (D1223) -->
    <OtherOnObject v-for="{ other, object } in others" :key="`${other.user}:${other.id}`" :other="other" :color="colorOf(state, other.user)" :style="otherStyle(object)" />

    <!-- my selection: the handles, drawn once for the three apps (the outline is the object's own) -->
    <!-- the handles are the object's: their mousedown, which follows the pointerdown, is no cell selection either -->
    <div v-if="selected && selectedBox" class="mine" data-testid="object-frame" :style="mineStyle" @mousedown.stop>
      <ObjectFrame :handles="handles" :turnable="turnable" :turn="selectedTurn" :turning="interaction.turningNow(selected.id)" :below="handleBelow" @handle="onHandleDown" @turn-down="onTurnDown" @turn-key="onTurnKey" />
    </div>

    <!-- a grid holds rows only (ARIA): the announcement of a turn lives outside it -->
    <Teleport to="body"><p class="sr" role="status" aria-live="polite">{{ turnSaid }}</p></Teleport>
    <Teleport v-if="popovers" :to="popovers">
      <RotatePopover v-if="rotating && rotatePreview" :x="rotating.x" :y="rotating.y" :rotation="rotatePreview.from" @preview="turning.previewRotateBy" @done="turning.doneRotateBy" @cancel="turning.cancelRotateBy" />
      <ContextMenu v-if="objectMenu" :x="objectMenu.x" :y="objectMenu.y" :items="objectItems" :label="t('Object menu')" @close="objectMenu = null" />
    </Teleport>
  </div>
</template>

<style scoped>
.object-layer {
  display: contents;
}
.mine {
  position: absolute;
  pointer-events: none;
  z-index: 3;
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}
.object {
  position: absolute;
  overflow: hidden;
  cursor: grab;
  touch-action: none;
  outline: 2px solid transparent;
}
.object.selected {
  outline-color: var(--app);
}
.object img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  pointer-events: none;
  user-select: none;
}
</style>
