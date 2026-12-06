<script setup lang="ts">
import { pointer } from '~/lib/objects'
import { cellAnchor, parseCellAnchor } from '~/lib/view-anchor'
import { usePointed } from '~/lib/pointed'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue'
import { cellLabel, columnName, inputOf, showFormatted, VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import { cellLook, DEFAULT_CELL_STYLE, styleAt, within, type CellLook } from '~/lib/cell-styles'
import { cycleObject, objectName, spoken } from '~/lib/descriptions'
import { ariaColCount, ariaRowCount, cellDomId, cellName, colIndexOf, rowIndexOf } from '~/lib/grid-a11y'
import { imageDataUrl } from '~/lib/images'
import { besideRect, centredScroll, CORNERS, HANDLES, type Handle } from '~/lib/geometry'
import { useObjectInteraction } from '~/lib/object-interaction'
import { joinedMenus, type ContextMenuOf } from '~/lib/menus/assemble'
import { pictureOf as clippedImport, useObjectClipboard } from '~/lib/object-clipboard'
import { nearestLine, stepFor } from '~/lib/sheet-object-host'
import { canTurn, degreesText, quarterTurn, SHIFT_STEP, stepTurn } from '~/lib/turning'
import type { MenuItem } from './MenuBar.vue'
import { containerView } from '~/lib/containers'
import {
  buildSizeTable,
  DEFAULT_COL_WIDTH,
  DEFAULT_ROW_HEIGHT,
  formatPercent,
  indexAt,
  lineRange,
  lineStart,
  percentChange,
  proportionalResize,
  SIZE_LIMITS,
  type Axis,
  type SizeTable,
} from '~/lib/line-sizes'
import { NO_MARKS, type SearchMarks } from '~/lib/sheet-search-host'
import { purposeVar, tableBoxes, type NameInfo, type TableBox } from '~/lib/names'
import { pivotBoxes } from '~/lib/pivots'
import { objectStyleHost } from '~/lib/object-style-host'
import { useI18n } from '~/lib/i18n'
import { currentLocale } from '~/lib/locale'
import { formatCodeOf, inkOf, symbolsFor } from '~/lib/number-format'
import { chipsOf, dotFractions, outcomeCaption, type Alt, type Summary } from '~/lib/outcomes'
import { colorOf, inkOn } from '~/lib/people'
import { nameTagInside } from '~/lib/name-tag'
import { ROLE_SHAPE, roleAt, type Role } from '~/lib/follow'
import { REFERENCE_COLORS, referencesIn } from '~/lib/pointing'
import { viewTints } from '~/lib/replay-tint'
import { bounds, parseTsv, toTsv, type Sel } from '~/lib/selection'
import type { Session, SheetObject } from '~/lib/session'
import type { StyleHost } from '~/lib/style-host'

/** The cell being edited (on which sheet), what is typed so far and where the caret stands in it. */
export interface EditState {
  sheet: string
  row: number
  col: number
  text: string
  caret: number
}

const props = defineProps<{
  session: Session
  sheet: string
  sel: Sel
  edit: EditState | null
  /** Typing a formula where a picked reference fits: a click picks cells instead of ending the edit. */
  pointing: boolean
  /** The last pick is the selection, so shift+click may extend it. */
  anchored: boolean
  /** The selected cells as a style host (`lib/cell-style-host.ts`): what the popover styles with no object selected. */
  cellHost?: StyleHost
  /** What a search found on this sheet, and what a replacement would show (`lib/search.ts`, E5.15). */
  marks?: SearchMarks
  /** The window's context menus, by the definition (D1644): an object's here. */
  menuOf: ContextMenuOf
}>()
const emit = defineEmits<{
  /** Asks the workspace to open the all-styles dialog, which owns the modal layer. */
  styles: []
  select: [sel: Sel, dragging: boolean]
  move: [dr: number, dc: number, extend: boolean, jump: boolean]
  type: [text: string]
  beginEdit: []
  'update:editText': [text: string]
  caret: [position: number]
  commit: [dir: 'down' | 'up' | 'right' | 'left']
  cancel: []
  clear: []
  paste: [rows: string[][]]
  selectAll: []
  /** A row or column header was right-clicked: open its menu (insert/delete/resize, mockup 1) at this point. */
  headerMenu: [axis: Axis, index: number, x: number, y: number]
  /** A floating object was selected (true) or let go of (false): the menus style it instead of the cells (D209). */
  object: [selected: boolean]
  /** Name & describe… was chosen for the selected object: the workspace owns the dialog. */
  describe: []
  /** "Move to Slide" was chosen for this chart (E6.31): the workspace moves it and shows the new slide. */
  'move-to-slide': [object: string]
  /** "Chart…" was chosen for this chart (E6.33, D1876): the workspace opens the panel on it. */
  'change-chart': [object: string]
  /** The purpose chip on a table's header was pressed (mock 2): open the purpose menu for that column at this point. */
  tableMenu: [table: NameInfo, offset: number, x: number, y: number]
  /** A cell was right-clicked (and selected, unless it is in the selection already): open its menu at this point; `row`
   * and `col` are the cell pressed. */
  cellMenu: [x: number, y: number, row: number, col: number]
  /** The cells in view changed (scrolling, resizing): what a followed computation has to cover (E6.23). */
  view: [view: { r0: number; r1: number; c0: number; c1: number }]
}>()

const W = DEFAULT_COL_WIDTH // a column's width when it has no size of its own
const H = DEFAULT_ROW_HEIGHT // a row's height when it has no size of its own
const HW = 52 // width of the row numbers
const HH = 26 // height of the column letters
const BORDER = 4 // px on either side of a header's line between two lines that still counts as "on" it, for dragging

const viewport = ref<HTMLElement | null>(null)
usePointed(props.session.state, viewport, (id) => `[data-object="${CSS.escape(id)}"]`)
const editor = ref<HTMLInputElement | null>(null)
const scroll = ref({ left: 0, top: 0 })
const size = ref({ w: 800, h: 600 })
let observer: ResizeObserver | null = null

const state = props.session.state
const { t } = useI18n()

// ------------------------------------------------------------------------------ row heights and column widths
// Sparse, like the server's own storage (D135): most lines are `H`/`W`, a few have their own size. While a border
// is being dragged (`resizeDrag`, below), the line(s) it affects are shown at their live, not-yet-sent size, so the
// grid reflows as the mouse moves instead of jumping once the server answers.
const dragPairs = computed<[number, number][]>(() => {
  const d = resizeDrag.value
  if (!d) return []
  const committed = (i: number) => (d.axis === 'col' ? props.session.colWidth(props.sheet, i) : props.session.rowHeight(props.sheet, i))
  return proportionalResize(d.lines, committed, d.first, d.to, SIZE_LIMITS[d.axis])
})
const liveRowHeights = computed<Map<number, number>>(() => {
  const base = state.rowHeights[props.sheet]
  if (resizeDrag.value?.axis !== 'row') return base ?? new Map()
  const merged = new Map(base ?? [])
  for (const [i, h] of dragPairs.value) merged.set(i, h)
  return merged
})
const liveColWidths = computed<Map<number, number>>(() => {
  const base = state.colWidths[props.sheet]
  if (resizeDrag.value?.axis !== 'col') return base ?? new Map()
  const merged = new Map(base ?? [])
  for (const [i, w] of dragPairs.value) merged.set(i, w)
  return merged
})
const rowTable = computed<SizeTable>(() => buildSizeTable(liveRowHeights.value, H))
const colTable = computed<SizeTable>(() => buildSizeTable(liveColWidths.value, W))

function rowHeightAt(row: number): number {
  return liveRowHeights.value.get(row) ?? H
}
function colWidthAt(col: number): number {
  return liveColWidths.value.get(col) ?? W
}

const totalW = computed(() => HW + lineStart(colTable.value, W, VIEW_COLS))
const totalH = computed(() => HH + lineStart(rowTable.value, H, VIEW_ROWS))

const range = computed(() => ({
  r0: indexAt(rowTable.value, H, scroll.value.top, VIEW_ROWS),
  r1: indexAt(rowTable.value, H, scroll.value.top + size.value.h - HH, VIEW_ROWS),
  c0: indexAt(colTable.value, W, scroll.value.left, VIEW_COLS),
  c1: indexAt(colTable.value, W, scroll.value.left + size.value.w - HW, VIEW_COLS),
}))

const x = (col: number) => HW + lineStart(colTable.value, W, col) - scroll.value.left
const y = (row: number) => HH + lineStart(rowTable.value, H, row) - scroll.value.top

const editHere = computed(() => props.edit !== null && props.edit.sheet === props.sheet)

// ------------------------------------------------------------------------------ tables (E6.5, mock 2)
/** What is drawn under the cells of each table in view: the tint of each column's purpose, the header, the frame and
 * the ghost row that says a table grows when something is typed below it. */
const tables = computed(() => tableBoxes(state.names, props.sheet, range.value))
/** What a pivot table's cells are (E6.30, mock 1): its headers, the labels, the totals. Shape and weight as well as
 * colour — a header is bold, a total has a rule above it — so that nothing rests on colour alone (BITV). */
const pivotParts = computed(() => pivotBoxes(state.pivots, props.sheet, range.value))
const headCells = computed(() => {
  const keys = new Set<number>()
  for (const t of tables.value) if (t.kind === 'head') keys.add(t.r0 * 100_000 + t.c0)
  // headers and totals of a pivot table are set in bold too (E6.30): the weight says what they are, not only the tint
  for (const p of pivotParts.value) {
    if (p.role === 'label' || p.role === 'value') continue
    for (let r = p.r0; r <= p.r1; r++) for (let c = p.c0; c <= p.c1; c++) keys.add(r * 100_000 + c)
  }
  return keys
})
function tableStyle(t: TableBox): Record<string, string> {
  const style: Record<string, string> = box(t.r0, t.c0, t.r1, t.c1)
  if (t.kind === 'column' || t.kind === 'head') style['--tint'] = purposeVar(t.purpose)
  return style
}
function onChip(event: MouseEvent, t: TableBox) {
  event.stopPropagation() // (the grid's own mousedown would move the selection)
  emit('tableMenu', t.table, t.offset, event.clientX, event.clientY)
}

/** The cells on screen as they are drawn (E6.13, D307): the filled ones with their words, and every one whose box
 * paints something — a background or a border, empty cells included, so a styled column shows to its last row.
 * Only the window is looked at, against only the style ranges that meet it: the number of elements and the work
 * are bounded by the screen, never by the sheet or by how many cells a style covers. */
const painted = computed(() => {
  void state.generation
  const { r0, r1, c0, c1 } = range.value
  const ranges = within(props.session.cellStyles(props.sheet), r0, c0, r1, c1)
  const styles = state.styles
  const facets = state.styleModel?.facets
  const looks = new Map<string, CellLook>() // a screen has a handful of combinations; work each out once
  const codes = new Map<string, string | null>() // the number format of each words style on screen (D378)
  const codeOf = (words: string) => {
    if (!codes.has(words)) codes.set(words, formatCodeOf(styles, state.numberFormats, words))
    return codes.get(words)!
  }
  const symbols = symbolsFor(currentLocale())
  const lookOf = (box: string, words: string, kind?: string) => {
    const id = `${box}|${words}|${kind ?? ''}`
    let look = looks.get(id)
    if (!look) looks.set(id, (look = cellLook(styles, facets, box, words, kind)))
    return look
  }
  type Drawn = { key: number; row: number; col: number; left: number; top: number; width: number; height: number }
  const boxes: (Drawn & { css: Record<string, string> })[] = []
  const texts: (Drawn & {
    text: string
    /** The colour the cell's number format asks for (`[Red]`), if any (D378). */
    ink: string | null
    kind: string
    look: CellLook
    spill: boolean
    head: boolean
    /** The alternatives of an input cell, as the chips drawn in it (E6.21). */
    chips: string[]
    /** What came out of a result of alternatives: its dots, and a caption for a screen reader (E6.21). */
    out: { dots: number[]; caption: string } | null
    /** The part the cell plays in the computation that is followed, and whether it is dimmed instead (E6.23). */
    role: Role | null
    dim: boolean
  })[] = []
  const heads = headCells.value
  const trace = state.trace // only the cells of this sheet are in it: another sheet's trace lights none of these
  const followed = trace !== null && trace.sheet === props.sheet
  for (let r = r0; r <= r1; r++) {
    for (let c = c0; c <= c1; c++) {
      const content = props.session.cell(props.sheet, r, c)
      const box = ranges.length ? styleAt(ranges, r, c, 'box').style : DEFAULT_CELL_STYLE
      const words = ranges.length ? styleAt(ranges, r, c, 'words').style : DEFAULT_CELL_STYLE
      const look = lookOf(box, words, content?.t)
      const at = { key: r * 100_000 + c, row: r, col: c, left: x(c), top: y(r), width: colWidthAt(c), height: rowHeightAt(r) }
      if (!look.plain) boxes.push({ ...at, css: look.box })
      if (content === null || (editHere.value && props.edit!.row === r && props.edit!.col === c)) continue
      const role = followed ? roleAt(trace, r, c) : null
      const shown = showFormatted(content, codeOf(words), symbols)
      texts.push({
        ...at,
        text: props.marks?.after.get(at.key) ?? shown.text,
        ink: inkOf(shown.colour),
        kind: content.t,
        look,
        spill: content.spill === true,
        head: heads.has(at.key),
        chips: content.alts ? chipsOf(content.alts as Alt[]) : [],
        out: content.out ? outcomeOf(content.out) : null,
        role,
        dim: followed && role === null,
      })
    }
  }
  return { boxes, texts }
})

/** The cells a search marks in the window: a band and an underline (never colour alone), a corner for a hit inside a
 * formula, a heavier frame for the one being looked at, and a lock for a cell a replacement would have to skip. */
const found = computed(() => {
  const marks = props.marks ?? NO_MARKS
  const { r0, r1, c0, c1 } = range.value
  const out: { key: number; style: Record<string, string>; current: boolean; formula: boolean; blocked: string | null; changes: boolean }[] = []
  const keys = new Set<number>([...marks.cells.keys(), ...marks.blocked.keys()])
  for (const key of keys) {
    const r = Math.floor(key / 100_000)
    const c = key % 100_000
    if (r < r0 || r > r1 || c < c0 || c > c1) continue
    const mark = marks.cells.get(key)
    out.push({
      key,
      style: { left: `${x(c)}px`, top: `${y(r)}px`, width: `${colWidthAt(c)}px`, height: `${rowHeightAt(r)}px` },
      current: mark?.current === true,
      formula: mark?.formula === true,
      blocked: marks.blocked.get(key) ?? null,
      changes: marks.after.has(key),
    })
  }
  return out
})
/** The dots under the median of a result cell, and what a screen reader hears of them. */
function outcomeOf(summary: Summary): { dots: number[]; caption: string } {
  return { dots: dotFractions(summary.points), caption: outcomeCaption(summary, t) }
}
/** What a screen reader hears of a cell's part in the computation (the shape and bar say it to the eye, BITV). */
function roleLabel(role: Role): string {
  if (role === 'input') return t('Input of the computation')
  return role === 'calc' ? t('Calculation step') : t('Result of the computation')
}

const PADDING = ['padding-top', 'padding-right', 'padding-bottom', 'padding-left']

/** A drawn cell's own CSS: where it is, its words, and the padding its box gives them. An error keeps the grid's
 * own colour for it. */
function textStyle(cell: { left: number; top: number; width: number; height: number; kind: string; look: CellLook; ink?: string | null }) {
  const words: Record<string, string> = cell.kind === 'error' ? { ...cell.look.words, color: '' } : { ...cell.look.words }
  if (cell.ink) words.color = cell.ink
  for (const side of PADDING) if (cell.look.box[side]) words[side] = cell.look.box[side]!
  return { ...words, left: `${cell.left}px`, top: `${cell.top}px`, width: `${cell.width}px`, height: `${cell.height}px` }
}

// ------------------------------------------------------------------------------ the grid's structure for a screen reader (UX-02)
// The cells are drawn by hand and only those on screen are elements, so the structure is said in ARIA: the size of the
// whole sheet, the row and column each drawn element sits in, and — since the focus stays on the grid itself —
// `aria-activedescendant` naming the cell the person is in. That cell is always drawn, empty or not, or there would be
// nothing to name. Words for it are `lib/grid-a11y.ts`'s; this is only where they are put.
const gridId = useId()
const idOf = (row: number, col: number) => cellDomId(gridId, row, col)

/** The active cell's name: where it is, what is in it, and what the eye gets from colour, shape or dots. */
const activeName = computed(() => {
  void state.generation
  const { row, col } = props.sel
  const ref = cellLabel(row, col)
  const content = props.session.cell(props.sheet, row, col)
  if (content === null) return cellName(null, ref)
  const trace = state.trace
  const role = trace !== null && trace.sheet === props.sheet ? roleAt(trace, row, col) : null
  const ranges = props.session.cellStyles(props.sheet)
  const words = ranges.length ? styleAt(ranges, row, col, 'words').style : DEFAULT_CELL_STYLE
  const code = formatCodeOf(state.styles, state.numberFormats, words)
  return cellName({
    ref,
    text: props.marks?.after.get(row * 100_000 + col) ?? showFormatted(content, code, symbolsFor(currentLocale())).text,
    kind: content.t,
    formula: content.f !== undefined && content.spill !== true,
    spill: content.spill === true,
    error: content.t === 'error' ? (content.d ?? '') : null,
    alternatives: content.alts ? chipsOf(content.alts as Alt[]) : [],
    outcome: content.out ? outcomeCaption(content.out, t) : null,
    role: role ? roleLabel(role) : null,
  })
})

/** The drawn rows: each with the cells that have something in them, and — in the active cell's row, when that cell is
 * empty — a blank one, so the active cell is always an element. */
const gridRows = computed(() => {
  const { r0, r1, c0, c1 } = range.value
  const byRow = new Map<number, typeof painted.value.texts>()
  for (const cell of painted.value.texts) {
    const list = byRow.get(cell.row)
    if (list) list.push(cell)
    else byRow.set(cell.row, [cell])
  }
  const { row: ar, col: ac } = props.sel
  const activeInView = ar >= r0 && ar <= r1 && ac >= c0 && ac <= c1
  const b = bounds(props.sel)
  const rows = []
  for (let r = r0; r <= r1; r++) {
    const cells = byRow.get(r) ?? []
    const blank = activeInView && r === ar && !cells.some((c) => c.col === ac) ? { col: ac, left: x(ac), top: y(ar), width: colWidthAt(ac), height: rowHeightAt(ar) } : null
    rows.push({ r, top: y(r), height: rowHeightAt(r), on: r >= b.r0 && r <= b.r1, cells, blank })
  }
  return rows
})
const inSelection = (row: number, col: number) => {
  const b = bounds(props.sel)
  return row >= b.r0 && row <= b.r1 && col >= b.c0 && col <= b.c1
}
/** The cell `aria-activedescendant` names: only one that is drawn, and not while the editor has taken the focus. */
const activeDescendant = computed(() => {
  if (editHere.value) return undefined
  const row = gridRows.value.find((r) => r.r === props.sel.row)
  if (!row) return undefined
  const drawn = row.blank !== null || row.cells.some((c) => c.col === props.sel.col)
  return drawn ? idOf(props.sel.row, props.sel.col) : undefined
})

const colHeads = computed(() => {
  const b = bounds(props.sel)
  const out = []
  for (let c = range.value.c0; c <= range.value.c1; c++) out.push({ c, left: x(c), width: colWidthAt(c), name: columnName(c), on: c >= b.c0 && c <= b.c1 })
  return out
})

const box = (r0: number, c0: number, r1: number, c1: number) => ({
  left: `${x(c0)}px`,
  top: `${y(r0)}px`,
  width: `${lineStart(colTable.value, W, c1 + 1) - lineStart(colTable.value, W, c0)}px`,
  height: `${lineStart(rowTable.value, H, r1 + 1) - lineStart(rowTable.value, H, r0)}px`,
})

const selectionStyle = computed(() => {
  const b = bounds(props.sel)
  return box(b.r0, b.c0, b.r1, b.c1)
})
const activeStyle = computed(() => box(props.sel.row, props.sel.col, props.sel.row, props.sel.col))

const outlines = computed(() => {
  const out: { id: string; style: Record<string, string>; name: string; locked: boolean; ai: boolean; tagInside: boolean }[] = []
  for (const [user, hold] of Object.entries(state.presence)) {
    if (user === state.me.user) continue
    const color = colorOf(state, user)
    hold.regions.forEach((region, i) => {
      if (region.kind !== 'cells' || region.range.first.sheet !== props.sheet) return
      const { first, last } = region.range
      const inside = nameTagInside(y(first.row) - HH)
      out.push({
        id: `${user}:${i}`,
        name: user,
        locked: hold.locked,
        ai: user.toLowerCase() === 'ai',
        tagInside: inside !== null,
        style: { ...box(first.row, first.col, last.row, last.col), '--who': color, '--who-ink': inkOn(color), '--tag-down': `${inside ?? 0}px` },
      })
    })
  }
  return out
})

/** The places a replay marks on this sheet: what the step on show changed, and what changed after it (D553). */
const tints = computed(() => viewTints(state))
const replayBoxes = computed(() =>
  tints.value.cells(props.sheet).map((c, i) => ({ id: `${c.tint}:${i}`, tint: c.tint, style: box(c.r0, c.c0, c.r1, c.c1) })),
)
const replayClass = (id: string) => {
  const tint = tints.value.object(id)
  return tint && `replay-${tint}`
}

// ------------------------------------------------------------------------------ floating objects (images)
/** The object selected on this sheet. Selecting it locks it, as in the other apps (D1223): a colleague who has it
 * locked keeps it, and the person is told; letting go shows the others my cells again. */
const selectedObject = ref<string | null>(null)
watch(selectedObject, async (id) => {
  if (!(await props.session.lockObject(id, props.sheet)) && selectedObject.value === id) selectedObject.value = null
})
/** Another sheet shown, or the grid gone: the object of this one is let go of. */
watch(() => props.sheet, () => (selectedObject.value = null))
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

/** The frame an object is drawn in: the preview of the gesture under way, else its own (sheet pixels from the first cell,
 * without the headers or the scroll), and the angle it is drawn at. */
function frameOf(o: SheetObject) {
  return interaction.frameOf(o.id) ?? { x: lineStart(colTable.value, W, o.anchor.col), y: lineStart(rowTable.value, H, o.anchor.row), w: o.w, h: o.h }
}
const turnCss = (degrees: number) => (degrees ? { transform: `rotate(${degrees}deg)` } : {})
/** The angle an object is drawn at: the turn being tried by the handle, else its own. */
const turnOf = (o: SheetObject) => interaction.rotationOf(o.id) ?? o.rotation
function objectStyle(o: SheetObject) {
  const f = frameOf(o)
  return { left: `${HW + f.x - scroll.value.left}px`, top: `${HH + f.y - scroll.value.top}px`, width: `${f.w}px`, height: `${f.h}px`, ...turnCss(turnOf(o)) }
}
/** A colleague's selection of an object: the object's box, with her name inside its top edge where above it would be
 * under the column letters (UX-86). */
function otherStyle(o: SheetObject) {
  const inside = nameTagInside(frameOf(o).y - scroll.value.top)
  return inside === null ? objectStyle(o) : { ...objectStyle(o), '--tag-top': `${inside}px` }
}
/** What a screen reader says for an object on the sheet: its kind and description, or that it is decoration. */
/** What a screen reader reads an object by: its own name, its description as its description (UX-126). */
const read = (o: SheetObject) => spoken(o, props.session.nameOf(o.id) ?? o.name, objectName(o))
const nameOf = (o: SheetObject) => read(o).name
/** Step the selection through the floating objects from the keyboard (Ctrl+Alt+PageDown / PageUp), keeping it in view. */
function stepObject(step: 1 | -1) {
  const id = cycleObject(objects.value.map((o) => o.id).reverse(), selectedObject.value, step) // front first (D1740)
  selectedObject.value = id
  if (id !== null) void nextTick(() => viewport.value?.querySelector(`[data-object="${CSS.escape(id)}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }))
}
/** Select an object and bring it into view, as much of it as the grid has room for, its top left corner first. */
function showObject(id: string) {
  const o = props.session.sheetObject(id)
  if (o) {
    const { x, y, w, h } = frameOf(o)
    revealBox(x, y, w, h)
  }
  selectedObject.value = id
}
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
  viewport.value?.focus()
  const definition = pointer(o, 'container')
  if (definition) await props.session.setContainerSource(definition, text)
}
function cancelContainer() {
  containerEditing.value = null
  viewport.value?.focus()
}
function pictureSrc(o: SheetObject): string | null {
  const image = pointer(o, 'image')
  const asset = image ? state.images[image] : null
  return asset ? imageDataUrl(asset) : null
}

// ------------------------------------------------------------------------------ the pointer: select, drag, size, turn (D1221)
/** A pointer position as a point of the sheet: pixels from the first cell, without the headers or the scroll. */
function toSheet(event: { clientX: number; clientY: number }) {
  const box = viewport.value?.querySelector('.stage')?.getBoundingClientRect()
  return { x: event.clientX - (box?.left ?? 0) - HW + scroll.value.left, y: event.clientY - (box?.top ?? 0) - HH + scroll.value.top }
}
/** The cell an object's top-left corner at (x, y) belongs to: the nearest one. */
const cornerCell = (px: number, py: number) => ({ row: nearestLine(rowTable.value, H, py, VIEW_ROWS), col: nearestLine(colTable.value, W, px, VIEW_COLS) })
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
    return { w: lineStart(colTable.value, W, VIEW_COLS), h: lineStart(rowTable.value, H, VIEW_ROWS) }
  },
  scale: 1,
  get readonly() {
    return readonlyHere()
  },
  toUnits: toSheet,
  subject(id) {
    const o = props.session.sheetObject(id)
    return o ? { id, frame: frameOf(o), rotation: o.rotation, aspect: aspectOf(o), grid: null } : null
  },
  async commit(change) {
    const o = props.session.sheetObject(change.id)
    if (!o) return
    const start = { x: lineStart(colTable.value, W, o.anchor.col), y: lineStart(rowTable.value, H, o.anchor.row), w: o.w, h: o.h }
    const step = stepFor(change, { start, anchor: { row: o.anchor.row, col: o.anchor.col }, cellAt: cornerCell })
    if (!step) return
    if (step.kind === 'move') return props.session.moveObject(o.id, step.row, step.col)
    if (step.kind === 'resize') return props.session.resizeObject(o.id, { row: step.row, col: step.col, w: step.w, h: step.h })
    return props.session.rotateObject(o.id, step.rotation)
  },
})
const { rotatePreview } = interaction
const selected = computed(() => (props.session.sheetObject(selectedObject.value) ?? null))
const selectedBox = computed(() => (selected.value ? frameOf(selected.value) : null))
const selectedTurn = computed(() => (selected.value ? turnOf(selected.value) : 0))
const turnSaid = ref('')
const turnable = computed(() => !!selected.value && canTurn(selected.value.kind) && !readonlyHere() && !containerEditing.value)
const handles = computed<Handle[]>(() => (!selected.value || readonlyHere() || containerEditing.value ? [] : aspectOf(selected.value) !== null ? CORNERS : HANDLES))
/** The turn handle would be under the column letters at the top: it goes below the object instead. */
const handleBelow = computed(() => !!selectedBox.value && HH + selectedBox.value.y - scroll.value.top < HH + 44)
const mineStyle = computed(() => {
  const f = selectedBox.value
  return f ? { left: `${HW + f.x - scroll.value.left}px`, top: `${HH + f.y - scroll.value.top}px`, width: `${f.w}px`, height: `${f.h}px`, ...turnCss(selectedTurn.value) } : {}
})

/** The press is the object's: it is selected, nothing below it (a cell, a header) gets it, and dragging moves it. `mousedown`
 * is stopped as well, since the grid's own cell selection listens to that one. */
function onObjectDown(event: PointerEvent, o: SheetObject) {
  if (event.button !== 0) return // another button only selects (its menu is the grid's `onHeaderContext`)
  event.stopPropagation()
  if (props.edit) emit('commit', 'down')
  viewport.value?.focus({ preventScroll: true }) // so Delete and Esc reach `onKey` even if the focus was elsewhere
  selectedObject.value = o.id
  if (readonlyHere() || containerEditing.value === o.id) return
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
function onTurnDown(event: PointerEvent) {
  const o = selected.value
  if (!o || !turnable.value || event.button !== 0) return
  event.stopPropagation()
  event.preventDefault() // the handle takes no focus from the mouse; the grid keeps it, so that Esc reaches it
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(o.id, 'turn', event)
}
/** The arrow keys on the turn handle: a degree, with Shift 15° (the same keys turn it back), Home upright. */
async function onTurnKey(event: KeyboardEvent) {
  const o = selected.value
  if (!o || !turnable.value) return
  const by: Record<string, number> = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }
  let to: number | null = null
  if (by[event.key] !== undefined) to = stepTurn(o.rotation, by[event.key]! * (event.shiftKey ? SHIFT_STEP : 1))
  else if (event.key === 'Home') to = 0
  if (to === null) return
  event.preventDefault()
  event.stopPropagation()
  if (to !== o.rotation && (await props.session.rotateObject(o.id, to))) turnSaid.value = t('Turned to {degrees}', { degrees: degreesText(props.session.sheetObject(o.id)?.rotation ?? to) })
}
function onPointerMove(event: PointerEvent) {
  interaction.move(event)
}
/** The release: one change is sent, and what was tried stays on screen until the answer is in. */
async function onPointerUp() {
  const change = await interaction.release()
  if (change?.kind === 'rotate') turnSaid.value = t('Turned to {degrees}', { degrees: degreesText(change.rotation) })
}

/** Format ▸ Rotate ▸ Rotate Right 90° / Rotate Left 90° (D1024, D1232): a quarter turn of the selected object. */
async function quarter(direction: 1 | -1, id: string | null = selectedObject.value) {
  const o = props.session.sheetObject(id) ?? null
  if (!o || !canTurn(o.kind)) return
  if (readonlyHere()) return props.session.tellLookOnly()
  const to = quarterTurn(o.rotation, direction)
  if (await props.session.rotateObject(o.id, to)) turnSaid.value = t('Turned to {degrees}', { degrees: degreesText(props.session.sheetObject(o.id)?.rotation ?? to) })
}

/** Rotate by…: the popover, beside the object. Its angles are previews on the sheet until Done. */
const rotating = ref<{ id: string; x: number; y: number } | null>(null)
function openRotateBy(id: string | null = selectedObject.value, at?: { x: number; y: number }) {
  const o = props.session.sheetObject(id) ?? null
  if (!o || !canTurn(o.kind)) return
  if (readonlyHere()) return props.session.tellLookOnly()
  const el = viewport.value?.querySelector(`[data-object="${CSS.escape(o.id)}"]`)
  const where = at ?? (el ? besideRect(el.getBoundingClientRect(), 264, window.innerWidth) : { x: 160, y: 180 })
  selectedObject.value = o.id
  if (!interaction.startRotateBy(o.id)) return
  rotating.value = { id: o.id, ...where }
}
async function doneRotateBy(angle: number) {
  rotating.value = null
  const change = await interaction.finishRotateBy(angle)
  if (change?.kind === 'rotate') turnSaid.value = t('Turned to {degrees}', { degrees: degreesText(angle) })
  viewport.value?.focus({ preventScroll: true })
}
function cancelRotateBy() {
  rotating.value = null
  interaction.cancel()
  viewport.value?.focus({ preventScroll: true })
}

// ------------------------------------------------------------------------------ the object menu and its clipboard (D1225, D1229)
/** A right press on an object, or the menu key with one selected: the object is selected and its own menu opens, where
 * the cell menu (or the browser's) would have. Called from `onHeaderContext`, which sees the event first. */
const objectMenu = ref<{ x: number; y: number; id: string } | null>(null)
/** Whether the menu key asked for a menu: Firefox says it at the corner of the window, Chromium in the middle of the grid
 * with no button. */
const byKey = (event: MouseEvent) => event.button === -1 || (event.clientX === 0 && event.clientY === 0)
function openObjectMenu(event: MouseEvent, id: string) {
  event.preventDefault()
  event.stopPropagation()
  if (props.edit) emit('commit', 'down')
  selectedObject.value = id
  const keyboard = byKey(event)
  const rect = viewport.value?.querySelector(`[data-object="${CSS.escape(id)}"]`)?.getBoundingClientRect()
  objectMenu.value = { id, x: keyboard && rect ? rect.left + 24 : event.clientX, y: keyboard && rect ? rect.top + 12 : event.clientY }
  if (keyboard) void nextTick(() => document.querySelector<HTMLElement>('[role=menu] button:enabled')?.focus()) // (so that the keyboard goes on in the menu, as on a slide)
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
    'format.apply-style': { run: () => openStyleMenu({ x: at.x, y: at.y }) },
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

/** Grid lines for the rows and columns currently in view, at their own (possibly resized) positions — a plain
 * repeating background, as it was before D135, can only draw lines evenly spaced apart. */
const rowLines = computed(() => {
  const out: { key: number; top: number }[] = []
  const { r0, r1 } = range.value
  for (let r = r0; r <= r1; r++) out.push({ key: r, top: y(r) + rowHeightAt(r) })
  return out
})
const colLines = computed(() => {
  const out: { key: number; left: number }[] = []
  const { c0, c1 } = range.value
  for (let c = c0; c <= c1; c++) out.push({ key: c, left: x(c) + colWidthAt(c) })
  return out
})

/** The cells the formula being typed refers to, outlined in the colour its reference has in the text. */
const referenced = computed(() => {
  if (!props.edit) return []
  const wanted = (name: string | null) =>
    name === null ? props.edit!.sheet : state.sheets.find((s) => s.name.toLowerCase() === name.toLowerCase())?.id
  const last = { row: VIEW_ROWS - 1, col: VIEW_COLS - 1 }
  return referencesIn(props.edit.text).flatMap((ref, i) =>
    wanted(ref.sheet) === props.sheet && ref.r0 <= last.row && ref.c0 <= last.col
      ? [{ key: i, color: REFERENCE_COLORS[i % REFERENCE_COLORS.length]!, style: box(ref.r0, ref.c0, Math.min(ref.r1, last.row), Math.min(ref.c1, last.col)) }]
      : [],
  )
})

const editorStyle = computed(() => {
  if (!props.edit) return {}
  const width = Math.max(colWidthAt(props.edit.col), Math.min(360, props.edit.text.length * 8 + 28))
  return { left: `${x(props.edit.col)}px`, top: `${y(props.edit.row)}px`, width: `${width}px`, height: `${rowHeightAt(props.edit.row)}px` }
})

// ------------------------------------------------------------------------------ loading what is in view
let pending = 0

function load() {
  cancelAnimationFrame(pending)
  pending = requestAnimationFrame(() => {
    const { r0, r1, c0, c1 } = range.value
    props.session.ensure(props.sheet, r0, r1, c0, c1).catch(() => undefined)
    props.session.ensureSizes(props.sheet).catch(() => undefined)
    props.session.ensureCellStyles(props.sheet).catch(() => undefined)
  })
}

function onScroll() {
  const el = viewport.value
  if (!el) return
  scroll.value = { left: el.scrollLeft, top: el.scrollTop }
  load()
}

function measure() {
  const el = viewport.value
  if (el) size.value = { w: el.clientWidth, h: el.clientHeight }
  load()
}

onMounted(() => {
  measure()
  emit('view', { ...range.value })
  observer = new ResizeObserver(measure)
  if (viewport.value) observer.observe(viewport.value)
  viewport.value?.focus()
})
onBeforeUnmount(() => {
  observer?.disconnect()
  cancelAnimationFrame(pending)
})
watch(() => [state.generation, props.sheet], load)

// ------------------------------------------------------------------------------ keeping the focus cell in view
function revealBox(x: number, y: number, w: number, h: number) {
  const el = viewport.value
  if (!el) return
  el.scrollLeft = Math.min(x, Math.max(el.scrollLeft, x + w - (el.clientWidth - HW)))
  el.scrollTop = Math.min(y, Math.max(el.scrollTop, y + h - (el.clientHeight - HH)))
}
function reveal(row: number, col: number, vertically: boolean, horizontally: boolean) {
  const el = viewport.value
  if (!el) return
  const left = lineStart(colTable.value, W, col)
  const top = lineStart(rowTable.value, H, row)
  const colW = colWidthAt(col)
  const rowH = rowHeightAt(row)
  if (horizontally) {
    if (left < el.scrollLeft) el.scrollLeft = left
    else if (left + colW > el.scrollLeft + el.clientWidth - HW) el.scrollLeft = left + colW - (el.clientWidth - HW)
  }
  if (vertically) {
    if (top < el.scrollTop) el.scrollTop = top
    else if (top + rowH > el.scrollTop + el.clientHeight - HH) el.scrollTop = top + rowH - (el.clientHeight - HH)
  }
}
/** Take the view to a cell, in the middle of the grid when it is out of sight (what following a replay does). */
function centre(row: number, col: number) {
  const el = viewport.value
  if (!el) return
  const left = centredScroll(lineStart(colTable.value, W, col), colWidthAt(col), el.scrollLeft, el.clientWidth, HW)
  const top = centredScroll(lineStart(rowTable.value, H, row), rowHeightAt(row), el.scrollTop, el.clientHeight, HH)
  if (left !== null) el.scrollLeft = left
  if (top !== null) el.scrollTop = top
}
watch(
  () => [props.sel.row, props.sel.col, props.sel.row2, props.sel.col2],
  ([row, col, row2, col2]) => {
    // a whole column (or row) was picked at its header: the view stays where it is instead of running to its far end
    const wholeColumn = row === 0 && row2 === VIEW_ROWS - 1
    const wholeRow = col === 0 && col2 === VIEW_COLS - 1
    reveal(row2!, col2!, !wholeColumn, !wholeRow)
  },
)

watch(
  editHere,
  async (editing) => {
    if (!editing) return
    await nextTick()
    const input = editor.value
    if (input) {
      input.focus()
      input.setSelectionRange(input.value.length, input.value.length)
    }
  },
)

// ------------------------------------------------------------------------------ mouse
let dragging = false

function stagePoint(event: MouseEvent): { px: number; py: number } | null {
  if (!(event.target as HTMLElement).closest('.stage')) return null
  const stage = viewport.value?.querySelector('.stage')
  if (!stage) return null
  const box = stage.getBoundingClientRect()
  return { px: event.clientX - box.left, py: event.clientY - box.top }
}

function cellAt(event: MouseEvent): { row: number; col: number; rowHead: boolean; colHead: boolean } | null {
  const p = stagePoint(event)
  if (!p) return null
  const { px, py } = p
  const col = indexAt(colTable.value, W, px - HW + scroll.value.left, VIEW_COLS)
  const row = indexAt(rowTable.value, H, py - HH + scroll.value.top, VIEW_ROWS)
  return { row, col, rowHead: px < HW, colHead: py < HH }
}

/** The column whose right border is within `BORDER` px of screen position `px` in the header strip, if any. */
function colBorderNear(px: number): number | null {
  const near = indexAt(colTable.value, W, px - HW + scroll.value.left, VIEW_COLS)
  for (const c of [near - 1, near]) {
    if (c < 0 || c >= VIEW_COLS) continue
    if (Math.abs(px - (x(c) + colWidthAt(c))) <= BORDER) return c
  }
  return null
}
/** Same as `colBorderNear`, for a row's bottom border in the row-number strip. */
function rowBorderNear(py: number): number | null {
  const near = indexAt(rowTable.value, H, py - HH + scroll.value.top, VIEW_ROWS)
  for (const r of [near - 1, near]) {
    if (r < 0 || r >= VIEW_ROWS) continue
    if (Math.abs(py - (y(r) + rowHeightAt(r))) <= BORDER) return r
  }
  return null
}

function onDown(event: MouseEvent) {
  if ((event.target as HTMLElement).closest('.editor')) return
  if (event.button !== 0) return
  const p = stagePoint(event)
  if (p) {
    if (p.py < HH && p.px >= HW) {
      const c = colBorderNear(p.px)
      if (c !== null) return startResizeDrag('col', c, event)
    }
    if (p.px < HW && p.py >= HH) {
      const r = rowBorderNear(p.py)
      if (r !== null) return startResizeDrag('row', r, event)
    }
  }
  const hit = cellAt(event)
  if (!hit) return
  selectedObject.value = null
  const picking = props.edit !== null && props.pointing // (then the focus stays in the text being typed)
  if (props.edit && !picking) emit('commit', 'down') // clicking elsewhere keeps what was typed
  if (!picking) viewport.value?.focus()
  event.preventDefault()
  const { row, col } = hit
  let next: Sel
  if (hit.rowHead && hit.colHead) next = { row: 0, col: 0, row2: VIEW_ROWS - 1, col2: VIEW_COLS - 1 }
  else if (hit.colHead) next = { row: 0, col, row2: VIEW_ROWS - 1, col2: col }
  else if (hit.rowHead) next = { row, col: 0, row2: row, col2: VIEW_COLS - 1 }
  else if (event.shiftKey && (!picking || props.anchored)) next = { ...props.sel, row2: row, col2: col }
  else next = { row, col, row2: row, col2: col }
  dragging = !hit.rowHead && !hit.colHead
  emit('select', next, dragging)
  window.addEventListener('mousemove', onDrag)
  window.addEventListener('mouseup', onUp)
}

function onDrag(event: MouseEvent) {
  if (!dragging) return
  const stage = viewport.value?.getBoundingClientRect()
  if (!stage) return
  const px = event.clientX - stage.left
  const py = event.clientY - stage.top
  const col = indexAt(colTable.value, W, px - HW + scroll.value.left, VIEW_COLS)
  const row = indexAt(rowTable.value, H, py - HH + scroll.value.top, VIEW_ROWS)
  if (row !== props.sel.row2 || col !== props.sel.col2) emit('select', { ...props.sel, row2: row, col2: col }, true)
}

function onUp() {
  dragging = false
  window.removeEventListener('mousemove', onDrag)
  window.removeEventListener('mouseup', onUp)
}
onBeforeUnmount(onUp)

function onDouble(event: MouseEvent) {
  const hit = cellAt(event)
  if (hit && !hit.rowHead && !hit.colHead) emit('beginEdit')
}

// ------------------------------------------------------------------------------ resizing rows and columns (D135)
// The rule agreed over the mockups (round 2): dragging the border that follows the top-most/left-most line of a
// multi-line selection scales every other selected line by the same percentage; any other border — including that
// same border with only one line selected — resizes just the one line it belongs to. `first`/`lines` below already
// encode which of those this drag is.
interface ResizeDrag {
  axis: Axis
  first: number
  lines: number[]
  startSize: number
  startClient: number
  to: number
}
const resizeDrag = ref<ResizeDrag | null>(null)

// The cells in view, for following a computation (E6.23). Here, after `resizeDrag`, which `range` reads when it is first
// worked out (a watch does that at once); the first report is in `onMounted`.
watch(range, (view) => emit('view', { ...view }))

function dragTarget(axis: Axis, index: number): { first: number; lines: number[] } {
  const b = bounds(props.sel)
  const whole = axis === 'col' ? props.sel.row === 0 && props.sel.row2 === VIEW_ROWS - 1 : props.sel.col === 0 && props.sel.col2 === VIEW_COLS - 1
  const lo = axis === 'col' ? b.c0 : b.r0
  const hi = axis === 'col' ? b.c1 : b.r1
  if (whole && index === lo && hi > lo) return { first: lo, lines: lineRange(lo, hi) }
  return { first: index, lines: [index] }
}

function startResizeDrag(axis: Axis, index: number, event: MouseEvent) {
  event.preventDefault()
  const target = dragTarget(axis, index)
  const startSize = axis === 'col' ? props.session.colWidth(props.sheet, target.first) : props.session.rowHeight(props.sheet, target.first)
  resizeDrag.value = { axis, first: target.first, lines: target.lines, startSize, startClient: axis === 'col' ? event.clientX : event.clientY, to: startSize }
  window.addEventListener('mousemove', onResizeMove)
  window.addEventListener('mouseup', onResizeUp)
}

function onResizeMove(event: MouseEvent) {
  const d = resizeDrag.value
  if (!d) return
  const client = d.axis === 'col' ? event.clientX : event.clientY
  const limits = SIZE_LIMITS[d.axis]
  d.to = Math.min(limits.hi, Math.max(limits.lo, d.startSize + (client - d.startClient)))
}

async function onResizeUp() {
  window.removeEventListener('mousemove', onResizeMove)
  window.removeEventListener('mouseup', onResizeUp)
  const d = resizeDrag.value
  if (!d) return
  const changed = Math.round(d.to) !== Math.round(d.startSize)
  const pairs = dragPairs.value
  resizeDrag.value = null
  if (changed) await props.session.resizeLines(props.sheet, d.axis, pairs)
}
onBeforeUnmount(() => {
  window.removeEventListener('mousemove', onResizeMove)
  window.removeEventListener('mouseup', onResizeUp)
})

/** The live "144 px · +50%" readout beside the dragged border (mockups 3/4). */
const dragTag = computed(() => {
  const d = resizeDrag.value
  if (!d) return null
  const text = `${Math.round(d.to)} px · ${formatPercent(percentChange(d.startSize, d.to))}`
  if (d.axis === 'col') return { left: x(d.first) + colWidthAt(d.first), top: HH + 8, text }
  return { left: HW + 8, top: y(d.first) + rowHeightAt(d.first), text }
})
/** The border being dragged, highlighted at its live position (on top of the ordinary grid line, which already
 * moved there too). */
const activeBorder = computed(() => {
  const d = resizeDrag.value
  if (!d) return null
  return d.axis === 'col' ? { axis: 'col' as const, pos: x(d.first) + colWidthAt(d.first) } : { axis: 'row' as const, pos: y(d.first) + rowHeightAt(d.first) }
})

/** Cursor feedback when hovering a resizable border, outside of an actual drag. */
const hoverAxis = ref<Axis | null>(null)
function onHeaderHover(event: MouseEvent) {
  if (resizeDrag.value || dragging) return
  const p = stagePoint(event)
  if (p && p.py < HH && p.px >= HW && colBorderNear(p.px) !== null) {
    hoverAxis.value = 'col'
  } else if (p && p.px < HW && p.py >= HH && rowBorderNear(p.py) !== null) {
    hoverAxis.value = 'row'
  } else {
    hoverAxis.value = null
  }
}

// ------------------------------------------------------------------------------ the row/column header menu
function onHeaderContext(event: MouseEvent) {
  if (event.shiftKey && event.clientX !== 0) return // Shift + right button: the browser's own menu, as in TextEditor.vue
  // An object is above the cells: a right press on it is its own, and never reaches the cell menu (D1222).
  const hitObject = (event.target as HTMLElement).closest<HTMLElement>('[data-object]')
  if (hitObject && viewport.value?.contains(hitObject)) return openObjectMenu(event, hitObject.dataset.object!)
  if (selectedObject.value && byKey(event)) return openObjectMenu(event, selectedObject.value)
  const hit = cellAt(event)
  if (hit && !hit.rowHead && !hit.colHead) {
    // A cell (E6.21–E6.23, mock computes-random-alternatives-follow-menus): outcomes, follow, resample, the clipboard.
    event.preventDefault()
    const at = bounds(props.sel)
    const inside = hit.row >= at.r0 && hit.row <= at.r1 && hit.col >= at.c0 && hit.col <= at.c1
    if (!inside) emit('select', { row: hit.row, col: hit.col, row2: hit.row, col2: hit.col }, false)
    emit('cellMenu', event.clientX, event.clientY, hit.row, hit.col)
    return
  }
  if (!hit || hit.rowHead === hit.colHead) return // the corner has no menu
  event.preventDefault()
  const axis: Axis = hit.colHead ? 'col' : 'row'
  const index = axis === 'col' ? hit.col : hit.row
  const b = bounds(props.sel)
  const whole = axis === 'col' ? props.sel.row === 0 && props.sel.row2 === VIEW_ROWS - 1 : props.sel.col === 0 && props.sel.col2 === VIEW_COLS - 1
  const within = whole && (axis === 'col' ? index >= b.c0 && index <= b.c1 : index >= b.r0 && index <= b.r1)
  if (!within) {
    const next: Sel = axis === 'col' ? { row: 0, col: index, row2: VIEW_ROWS - 1, col2: index } : { row: index, col: 0, row2: index, col2: VIEW_COLS - 1 }
    emit('select', next, false)
  }
  emit('headerMenu', axis, index, event.clientX, event.clientY)
}

// ------------------------------------------------------------------------------ keyboard
const ARROWS: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }

function onKey(event: KeyboardEvent) {
  if (props.edit || containerEditing.value) return
  if ((event.target as HTMLElement).closest('[role=dialog]')) return // a popover in the grid (Rotate by…) has its own keys: Enter there submits
  if ((event.key === 'Enter' || event.key === 'F2') && selectedObject.value && props.session.sheetObject(selectedObject.value)?.kind === 'container') {
    event.preventDefault()
    return beginContainerEdit(props.session.sheetObject(selectedObject.value))
  }
  const mod = event.ctrlKey || event.metaKey
  const arrow = ARROWS[event.key]
  if (event.key === 'Escape' && interaction.cancel()) {
    event.preventDefault() // what was being tried is dropped; the object is as it was
    return
  }
  if (arrow && selected.value && !mod) {
    // the object is what the keys move: one cell, five with Shift (the anchor is a cell)
    event.preventDefault()
    if (!readonlyHere()) {
      const o = selected.value
      const step = event.shiftKey ? 5 : 1
      const row = Math.max(0, Math.min(VIEW_ROWS - 1, o.anchor.row + arrow[0] * step))
      const col = Math.max(0, Math.min(VIEW_COLS - 1, o.anchor.col + arrow[1] * step))
      if (row !== o.anchor.row || col !== o.anchor.col) void props.session.moveObject(o.id, row, col)
    }
    return
  }
  if (arrow) {
    event.preventDefault()
    emit('move', arrow[0], arrow[1], event.shiftKey, mod)
  } else if (event.key === 'Tab') {
    event.preventDefault()
    emit('move', 0, event.shiftKey ? -1 : 1, false, false)
  } else if (event.key === 'Enter') {
    event.preventDefault()
    if (event.shiftKey) emit('move', -1, 0, false, false)
    else emit('beginEdit')
  } else if (event.key === 'F2') {
    event.preventDefault()
    emit('beginEdit')
  } else if (event.key === 'PageDown' || event.key === 'PageUp') {
    event.preventDefault()
    const rows = Math.max(1, Math.floor((size.value.h - HH) / H) - 1)
    emit('move', event.key === 'PageDown' ? rows : -rows, 0, event.shiftKey, false)
  } else if (event.key === 'Home') {
    event.preventDefault()
    emit('move', 0, -VIEW_COLS, event.shiftKey, false)
  } else if (event.key === 'Escape' && selectedObject.value) {
    event.preventDefault()
    selectedObject.value = null
  } else if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    if (selectedObject.value) void removeSelected()
    else emit('clear')
  } else if (mod && event.key.toLowerCase() === 'a') {
    event.preventDefault()
    emit('selectAll')
  } else if (!mod && !event.altKey && event.key.length === 1) {
    event.preventDefault()
    emit('type', event.key)
  }
}

function reportCaret(event: Event) {
  const position = (event.target as HTMLInputElement).selectionStart
  if (position !== null) emit('caret', position)
}

function onEditorInput(event: Event) {
  emit('update:editText', (event.target as HTMLInputElement).value)
  reportCaret(event)
}

function onEditorKey(event: KeyboardEvent) {
  event.stopPropagation()
  if (event.key === 'Enter') {
    event.preventDefault()
    emit('commit', event.shiftKey ? 'up' : 'down')
  } else if (event.key === 'Tab') {
    event.preventDefault()
    emit('commit', event.shiftKey ? 'left' : 'right')
  } else if (event.key === 'Escape') {
    event.preventDefault()
    emit('cancel')
  }
}

// ------------------------------------------------------------------------------ clipboard
function onCopy(event: ClipboardEvent) {
  if (props.edit) return
  const b = bounds(props.sel)
  if ((b.r1 - b.r0 + 1) * (b.c1 - b.c0 + 1) > 50_000) return
  const rows: string[][] = []
  for (let r = b.r0; r <= b.r1; r++) {
    const row: string[] = []
    for (let c = b.c0; c <= b.c1; c++) row.push(inputOf(props.session.cell(props.sheet, r, c)))
    rows.push(row)
  }
  event.clipboardData?.setData('text/plain', toTsv(rows))
  event.preventDefault()
}

function onPaste(event: ClipboardEvent) {
  if (props.edit) return
  const text = event.clipboardData?.getData('text/plain')
  if (!text) return
  event.preventDefault()
  emit('paste', parseTsv(text))
}

// ------------------------------------------------------------------------------ the style menu (E9.7, D203)
/** A floating object's own look: its fill, its border. The same menu composes and creates use — what it styles is
 * whatever `objectStyleHost` says is selected, which here is this grid's own `selectedObject`. */
const styleMenu = ref<{ x: number; y: number; mode?: 'edit' | 'apply'; cells: boolean } | null>(null)
watch(selectedObject, (id) => emit('object', id !== null))
const styleHost = objectStyleHost({
  get readOnly() {
    return props.session.readOnly
  },
  get styles() {
    return props.session.styleViews()
  },
  get roles() {
    return props.session.state.palette?.roles ?? []
  },
  get readings() {
    return props.session.state.palette?.readings ?? []
  },
  get selected() {
    const id = selectedObject.value
    return id ? props.session.sheetObject(id) ?? null : null
  },
  get model() {
    return props.session.state.styleModel
  },
  get bodies() {
    return props.session.bodies()
  },
  applyStyle: (targets, style, slot) => props.session.applyStyle(targets, style, slot),
  changeStyle: (style, edit) => props.session.changeStyle(style, edit),
  deviateStyle: (parent, targets, slot, edit) => props.session.deviateStyle(parent, targets, slot, edit),
  renameStyle: (style, name) => props.session.renameStyle(style, name),
  checkCss: (text) => props.session.checkCss(text),
  setRole: (role, colour) => props.session.setRole(role, colour),
})

/** Format ▸ Edit this style…, Apply style…, Shift+F10: beside the selected object, so it stays in view — or, with no
 * object selected, beside the selected cells, styling them (`computes-cell-style-popover.svg`). */
function openStyleMenu(at?: { x: number; y: number }, mode: 'edit' | 'apply' = 'edit') {
  const cells = !selectedObject.value
  if (cells && !props.cellHost) return
  const el = cells ? viewport.value?.querySelector('.selection') : viewport.value?.querySelector(`[data-object="${CSS.escape(selectedObject.value!)}"]`)
  const where = at ?? (el ? besideRect(el.getBoundingClientRect(), mode === 'apply' ? 280 : 360, window.innerWidth) : { x: 160, y: 180 })
  styleMenu.value = { ...where, mode, cells }
}

/** Where a popover about a cell goes: just under it, in window coordinates; `null` while the cell is not in view. */
function anchorPoint(row: number, col: number): { x: number; y: number } | null {
  const el = viewport.value
  if (!el) return null
  const { r0, r1, c0, c1 } = range.value
  if (row < r0 || row > r1 || col < c0 || col > c1) return null
  const at = el.getBoundingClientRect()
  return { x: at.left + x(col), y: at.top + y(row) + rowHeightAt(row) + 4 }
}

/** The cell at the top left of what is in sight: where the person was, for "Back where I was" (D1312). */
function viewAnchor(): string {
  return cellAnchor(range.value.r0, range.value.c0)
}
/** Scroll so that the cell an anchor names is at the top left again. */
function scrollToAnchor(anchor: string) {
  const at = parseCellAnchor(anchor)
  const el = viewport.value
  if (!at || !el) return
  el.scrollLeft = lineStart(colTable.value, W, at.col)
  el.scrollTop = lineStart(rowTable.value, H, at.row)
}

defineExpose({
  viewAnchor,
  scrollToAnchor,
  anchorPoint,
  /** Bring a cell into sight, in the middle of the grid if it was out of it (a replay shows what a step touched, D551). */
  centre,
  focus: () => viewport.value?.focus(),
  selectObject: (id: string) => (selectedObject.value = id),
  showObject,
  openRotateBy,
  quarter,
  /** Paste a picture that was cut or copied (false: there is none, the cells are pasted instead). */
  paste: () => clip.paste(),
  /** Edit Text: write in the object selected, where it holds words (a container). */
  editText: () => beginContainerEdit(props.session.sheetObject(selectedObject.value)),
  stepObject,
  openStyleMenu,
  /** What the Format menu ticks and disables itself by. */
  selectedObject: () => selectedObject.value,
})
</script>

<template>
  <div
    ref="viewport"
    class="viewport"
    :class="{ 'resize-col': hoverAxis === 'col' || resizeDrag?.axis === 'col', 'resize-row': hoverAxis === 'row' || resizeDrag?.axis === 'row' }"
    tabindex="0"
    role="grid"
    :aria-label="t('Sheet {name}', { name: sheet })"
    :aria-rowcount="ariaRowCount(VIEW_ROWS)"
    :aria-colcount="ariaColCount(VIEW_COLS)"
    aria-multiselectable="true"
    :aria-activedescendant="activeDescendant"
    @scroll.passive="onScroll"
    @mousedown="onDown"
    @mousemove.passive="onHeaderHover"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="interaction.cancel()"
    @dblclick="onDouble"
    @contextmenu.capture="onHeaderContext"
    @keydown="onKey"
    @copy="onCopy"
    @paste="onPaste"
  >
    <div class="canvas" :style="{ width: `${totalW}px`, height: `${totalH}px` }">
      <div class="stage" :style="{ width: `${size.w}px`, height: `${size.h}px` }">
        <div
          v-for="tb in tables"
          :key="tb.key"
          class="table"
          :class="[tb.kind, tb.kind === 'frame' || tb.kind === 'ghost' ? `purpose-${tb.purpose}` : '']"
          :style="tableStyle(tb)"
          :data-table="tb.table.name"
          aria-hidden="true"
        >
          <span v-if="tb.kind === 'ghost'" class="ghost-label">{{ t('type here to add a row') }}</span>
        </div>
        <div v-for="pb in pivotParts" :key="pb.key" class="pivotpart" :class="`role-${pb.role}`" :style="box(pb.r0, pb.c0, pb.r1, pb.c1)" :data-pivot-role="pb.role" aria-hidden="true" />
        <div v-for="rl in rowLines" :key="`r${rl.key}`" class="gridline horiz" :style="{ top: `${rl.top}px` }" />
        <div v-for="cl in colLines" :key="`c${cl.key}`" class="gridline vert" :style="{ left: `${cl.left}px` }" />
        <div
          v-for="b in painted.boxes"
          :key="`b${b.key}`"
          class="cellbox"
          :style="{ ...b.css, left: `${b.left}px`, top: `${b.top}px`, width: `${b.width}px`, height: `${b.height}px` }"
        />
        <div v-for="row in gridRows" :key="`row${row.r}`" class="gridrow" role="row" :aria-rowindex="rowIndexOf(row.r)">
          <div class="rowhead" :class="{ on: row.on }" role="rowheader" aria-colindex="1" :style="{ top: `${row.top}px`, height: `${row.height}px` }">{{ row.r + 1 }}</div>
          <div
            v-for="cell in row.cells"
            :id="idOf(cell.row, cell.col)"
            :key="cell.key"
            class="cell"
            role="gridcell"
            :aria-colindex="colIndexOf(cell.col)"
            :aria-selected="inSelection(cell.row, cell.col)"
            :aria-label="cell.row === sel.row && cell.col === sel.col ? activeName : undefined"
            :class="[
              cell.kind,
              cell.look.align,
              cell.look.valign,
              { wrap: cell.look.wrap, spill: cell.spill, head: cell.head, alts: cell.chips.length > 0, dim: cell.dim },
              cell.role ? `lit lit-${cell.role}` : '',
            ]"
            :style="textStyle(cell)"
            :data-role="cell.role ?? undefined"
            :title="cell.role ? roleLabel(cell.role) : undefined"
          >
            <span v-if="cell.role" class="mark" :class="ROLE_SHAPE[cell.role]" aria-hidden="true" />
            <span v-if="cell.chips.length" class="chips" role="list">
              <span v-for="(chip, i) in cell.chips" :key="i" class="alt" role="listitem">{{ chip }}</span>
            </span>
            <template v-else-if="cell.out">
              <span class="words"><span class="approx" aria-hidden="true">≈ </span>{{ cell.text }}</span>
              <span class="strip" role="img" :aria-label="cell.out.caption">
                <span v-for="(f, i) in cell.out.dots" :key="i" class="dot" :style="{ left: `${f * 100}%` }" />
              </span>
            </template>
            <span v-else class="words">{{ cell.text }}</span>
          </div>
          <div
            v-if="row.blank"
            :id="idOf(row.r, row.blank.col)"
            class="cell blank"
            role="gridcell"
            :aria-colindex="colIndexOf(row.blank.col)"
            :aria-selected="true"
            :aria-label="activeName"
            :style="{ left: `${row.blank.left}px`, top: `${row.blank.top}px`, width: `${row.blank.width}px`, height: `${row.blank.height}px` }"
          />
        </div>

        <template v-for="tb in tables" :key="`chip-${tb.key}`">
          <button
            v-if="tb.kind === 'head' && tb.table.kind === 'range'"
            type="button"
            class="chip"
            :style="{ left: `${x(tb.c0) + colWidthAt(tb.c0) - 20}px`, top: `${y(tb.r0) + 5}px` }"
            :title="t('{name} · {purpose} — change what this column is for', { name: tb.table.name, purpose: tb.purpose })"
            :aria-label="t('purpose of {name} column {n}', { name: tb.table.name, n: tb.offset + 1 })"
            @mousedown.stop.prevent
            @click="onChip($event, tb)"
          >▾</button>
        </template>

        <div
          v-for="f in found"
          :key="`f${f.key}`"
          class="found"
          :class="{ current: f.current, formula: f.formula, blocked: f.blocked !== null, changes: f.changes }"
          :style="f.style"
          :data-search-mark="f.current ? 'current' : 'match'"
        />
        <div class="selection" :class="{ picking: edit && pointing }" :style="selectionStyle" />
        <div class="active" :class="{ picking: edit && pointing }" :style="activeStyle" />
        <div v-for="r in referenced" :key="r.key" class="reference" :style="{ ...r.style, '--color': r.color }" />

        <div
          v-for="o in objects"
          :key="o.id"
          class="object"
          :class="[{ selected: o.id === selectedObject }, replayClass(o.id)]"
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

        <div v-for="b in replayBoxes" :key="b.id" class="replay-box" :class="b.tint" :style="b.style" data-testid="replay-tint" />
        <div v-for="o in outlines" :key="o.id" class="outline" :class="{ locked: o.locked, ai: o.ai, 'tag-inside': o.tagInside }" :style="o.style">
          <span class="tag">{{ o.name }}<template v-if="o.locked"> {{ t('· editing') }}</template></span>
        </div>

        <div v-if="activeBorder" class="active-border" :class="activeBorder.axis" :style="activeBorder.axis === 'col' ? { left: `${activeBorder.pos}px` } : { top: `${activeBorder.pos}px` }" />
        <div v-if="dragTag" class="size-tag" :style="{ left: `${dragTag.left}px`, top: `${dragTag.top}px` }">{{ dragTag.text }}</div>

        <input
          v-if="editHere"
          ref="editor"
          data-editing
          class="editor mono"
          :style="editorStyle"
          :value="edit!.text"
          spellcheck="false"
          autocomplete="off"
          :aria-label="t('editing cell')"
          @input="onEditorInput"
          @keyup="reportCaret"
          @click="reportCaret"
          @keydown="onEditorKey"
        >

        <div class="colheads" role="row" aria-rowindex="1">
          <div v-for="h in colHeads" :key="h.c" class="colhead" :class="{ on: h.on }" role="columnheader" :aria-colindex="colIndexOf(h.c)" :style="{ left: `${h.left - HW}px`, width: `${h.width}px` }">{{ h.name }}</div>
        </div>
        <div class="corner" aria-hidden="true" />
      </div>
    </div>
    <!-- a grid holds rows only (ARIA): the announcement of a turn lives outside it -->
    <Teleport to="body"><p class="sr" role="status" aria-live="polite">{{ turnSaid }}</p></Teleport>
    <RotatePopover v-if="rotating && rotatePreview" :x="rotating.x" :y="rotating.y" :rotation="rotatePreview.from" @preview="interaction.previewRotateBy" @done="doneRotateBy" @cancel="cancelRotateBy" />
    <ContextMenu v-if="objectMenu" :x="objectMenu.x" :y="objectMenu.y" :items="objectItems" :label="t('Object menu')" @close="objectMenu = null" />
    <StyleMenu v-if="styleMenu" :host="styleMenu.cells && cellHost ? cellHost : styleHost" :x="styleMenu.x" :y="styleMenu.y" :mode="styleMenu.mode" @close="styleMenu = null" @styles="((styleMenu = null), emit('styles'))" />
  </div>
</template>

<style scoped>
.viewport {
  position: relative;
  overflow: auto;
  background: var(--surface);
  outline: none;
  min-height: 0;
  min-width: 0;
}
.viewport.resize-col {
  cursor: col-resize;
}
.viewport.resize-row {
  cursor: row-resize;
}
.canvas {
  position: relative;
}
.stage {
  position: sticky;
  top: 0;
  left: 0;
  overflow: hidden;
  font-size: 13px;
  user-select: none;
}
.gridline {
  position: absolute;
  background: var(--line);
}
.gridline.horiz {
  left: 0;
  right: 0;
  height: 1px;
}
.gridline.vert {
  top: 0;
  bottom: 0;
  width: 1px;
}
.cell {
  position: absolute;
  display: flex;
  align-items: center;
  padding: 0 7px;
  overflow: hidden;
  font-variant-numeric: tabular-nums;
}
.cell .words {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  line-height: 1.4;
}
/* Vertical alignment and wrapping come from the cell's box (CSS_VERSION 3, D307). */
.cell.top {
  align-items: flex-start;
  padding-top: 4px;
}
.cell.bottom {
  align-items: flex-end;
  padding-bottom: 4px;
}
.cell.wrap .words {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.cell.right {
  text-align: right;
}
.cell.center {
  text-align: center;
}
.cell.justify {
  text-align: justify;
}
.cell.bool,
.cell.error {
  font-weight: 500;
}
/* Alternatives (E6.21, mocks computes-alternatives-*): an input cell with several values shows each as a chip. */
.cell.alts {
  gap: 3px;
}
.cell .chips {
  display: flex;
  flex: 1;
  gap: 3px;
  min-width: 0;
  overflow: hidden;
}
.cell .alt {
  flex: none;
  padding: 0 6px;
  border: 1px solid color-mix(in srgb, var(--apricot) 80%, var(--ink));
  border-radius: 9px;
  background: var(--purpose-input);
  color: var(--ink);
  font-size: 0.85em;
  line-height: 1.5;
  white-space: nowrap;
}
/* A result of alternatives: the median, and under it one dot for each outcome (thinned), from least to greatest. */
.cell .approx {
  color: var(--muted);
}
.cell .strip {
  position: absolute;
  left: 7px;
  right: 7px;
  bottom: 2px;
  height: 4px;
  pointer-events: none;
}
.cell .strip .dot {
  position: absolute;
  top: 0;
  width: 4px;
  height: 4px;
  margin-left: -2px;
  border-radius: 50%;
  background: var(--app-text);
}
/* Following a computation (E6.23, mocks computes-follow-computation-*): the connected cells light up with the part
 * they play — a bar at the left, a shape and a tint — and every other cell dims. Shape and bar, not colour alone
 * (BITV); the dimmed text keeps better than 4.5:1 on both surfaces. Nothing is drawn between cells. */
.cell.lit {
  --role: var(--iris);
  background: color-mix(in srgb, var(--role) 18%, var(--surface));
  box-shadow: inset 3px 0 0 var(--role);
  padding-left: 12px;
}
.cell.lit-input {
  --role: var(--apricot);
}
.cell.lit-calc {
  --role: var(--iris);
}
.cell.lit-output {
  --role: var(--teal);
}
.cell.dim {
  opacity: 0.72;
}
.cell .mark {
  position: absolute;
  left: 4px;
  top: 3px;
  width: 6px;
  height: 6px;
  background: var(--role);
  pointer-events: none;
}
.cell .mark.dot {
  border-radius: 50%;
}
.cell .mark.diamond {
  transform: rotate(45deg) scale(0.85);
}
/* A cell's box: its background and borders, under the words and the selection. */
.cellbox {
  position: absolute;
  box-sizing: border-box;
  pointer-events: none;
}
.cell.error {
  color: var(--rose);
}
.cell.head {
  font-weight: 600;
}
.cell.spill {
  cursor: default; /* part of a query result: not typed into (it is not stored) */
}
.table {
  position: absolute;
  pointer-events: none;
}
.table.column,
.table.head {
  background: var(--tint);
}
.table.head {
  background: color-mix(in srgb, var(--tint) 100%, var(--ink) 6%);
  border-bottom: 2px solid color-mix(in srgb, var(--app) 55%, transparent);
}
.table.frame {
  border: 1.5px solid color-mix(in srgb, var(--iris) 70%, transparent);
  border-radius: 2px;
}
.table.frame.purpose-result {
  border-color: color-mix(in srgb, var(--teal) 80%, transparent);
}
.pivotpart {
  position: absolute;
  pointer-events: none;
  box-sizing: border-box;
}
.pivotpart.role-corner,
.pivotpart.role-field,
.pivotpart.role-header {
  background: color-mix(in srgb, var(--purpose-result) 100%, var(--ink) 8%);
}
.pivotpart.role-corner {
  border-bottom: 2px solid color-mix(in srgb, var(--teal) 55%, transparent);
}
.pivotpart.role-label {
  background: color-mix(in srgb, var(--purpose-result) 70%, transparent);
}
.pivotpart.role-total {
  background: color-mix(in srgb, var(--purpose-result) 100%, var(--ink) 14%);
  border-top: 1.5px solid color-mix(in srgb, var(--teal) 70%, transparent);
}
.table.ghost {
  border: 1px dashed var(--line-field);
  background: color-mix(in srgb, var(--mist) 35%, transparent);
}
.ghost-label {
  display: block;
  padding: 0 8px;
  line-height: 24px;
  font-size: 12px;
  font-style: italic;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
}
.chip {
  position: absolute;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--muted);
  font-size: 11px;
  line-height: 16px;
  cursor: pointer;
  z-index: 3;
}
.chip:hover {
  background: color-mix(in srgb, var(--app) 18%, transparent);
  color: var(--text);
}
.selection {
  position: absolute;
  background: color-mix(in srgb, var(--app) 9%, transparent);
  border: 1px solid color-mix(in srgb, var(--app) 60%, transparent);
  pointer-events: none;
}
.active {
  position: absolute;
  border: 2px solid var(--app);
  pointer-events: none;
}
.selection.picking,
.active.picking {
  border-style: dashed;
}
.found {
  position: absolute;
  box-sizing: border-box;
  pointer-events: none;
  background: color-mix(in srgb, var(--purpose-input) 55%, transparent);
  border-bottom: 3px solid var(--app);
}
.found.current {
  border: 2px solid var(--ink);
  background: color-mix(in srgb, var(--purpose-input) 80%, transparent);
}
.found.formula::after {
  content: '';
  position: absolute;
  top: 0;
  right: 0;
  border-top: 8px solid var(--app);
  border-left: 8px solid transparent;
}
.found.blocked {
  background: repeating-linear-gradient(135deg, transparent 0 4px, var(--faint) 4px 8px);
  border-bottom-style: dashed;
}
.found.changes {
  background: color-mix(in srgb, var(--app) 22%, transparent);
}
.reference {
  position: absolute;
  border: 2px solid var(--color);
  background: color-mix(in srgb, var(--color) 8%, transparent);
  pointer-events: none;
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
.outline {
  position: absolute;
  border: 2px solid var(--who);
  pointer-events: none;
}
.outline.locked {
  background: color-mix(in srgb, var(--who) 14%, transparent);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--who) 25%, transparent);
}
.outline .tag {
  position: absolute;
  left: -2px;
  bottom: 100%;
  background: var(--who);
  color: var(--who-ink);
  font-size: 11px;
  font-weight: 500;
  line-height: 1;
  padding: 3px 6px;
  border-radius: 6px 6px 6px 0;
  white-space: nowrap;
}
.outline.tag-inside .tag {
  top: var(--tag-down);
  bottom: auto;
  border-radius: 0 6px 6px 6px;
}
.active-border {
  position: absolute;
  background: var(--app);
  pointer-events: none;
  z-index: 4;
}
.active-border.col {
  top: 0;
  bottom: 0;
  width: 2px;
}
.active-border.row {
  left: 0;
  right: 0;
  height: 2px;
}
.size-tag {
  position: absolute;
  z-index: 5;
  background: var(--app);
  color: #fff;
  font-size: 11px;
  font-weight: 500;
  line-height: 1;
  padding: 3px 7px;
  border-radius: 6px;
  white-space: nowrap;
  pointer-events: none;
  font-variant-numeric: tabular-nums;
}
.editor {
  position: absolute;
  z-index: 3;
  border: 2px solid var(--app);
  background: var(--surface);
  padding: 0 6px;
  font-size: 13px;
  outline: none;
  user-select: text;
}
.gridrow {
  height: 0; /* a row is only a name for its cells for a screen reader: they are placed by the stage, not by it */
}
.colheads {
  z-index: 3;
  position: absolute;
  top: 0;
  left: 52px;
  right: 0;
  height: 26px;
  overflow: hidden;
  pointer-events: none;
}
.colhead,
.rowhead,
.corner {
  position: absolute;
  background: var(--page);
  color: var(--muted);
  font-size: 12px;
  display: grid;
  place-items: center;
  border-right: 1px solid var(--line);
  border-bottom: 1px solid var(--line);
}
.colhead {
  top: 0;
  height: 26px;
}
.rowhead {
  z-index: 2; /* above the cells that scroll beneath it, below the corner and the column letters */
  left: 0;
  width: 52px;
  pointer-events: none;
}
.colhead.on,
.rowhead.on {
  background: var(--mist);
  color: var(--ink);
  font-weight: 500;
}
.corner {
  z-index: 4;
  left: 0;
  top: 0;
  width: 52px;
  height: 26px;
}
</style>
