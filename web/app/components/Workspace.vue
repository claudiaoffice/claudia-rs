<script setup lang="ts">
import { pasteRefusedNotice, readClipboardText } from '~/lib/clipboard'
import { sheetsScrapbookHost } from '~/lib/scrapbook-sheets'
import { lookOnly } from '~/lib/replay'
// A workbook: the formula bar, the grid (or a slide), the sheet tabs, inside the document window every app shares
// (DocumentFrame).
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { cellLabel, inputOf, rangeLabel, parseCell, show, VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import {
  applyCompletion,
  blockerOf,
  completionsAt,
  didYouMean,
  guessHeader,
  nameAt,
  nameBoxAction,
  replaceWord,
  visibleNames,
  withPurpose,
  type Completion,
  type NameBoxAction,
  type NameDraft,
  type NameInfo,
  type NameRegion,
  type Purpose,
} from '~/lib/names'
import { queryOfFormula } from '~/lib/sql'
import { pivotAt, roleAt, roleLabel, valueIndexFor } from '~/lib/pivots'
import { pointTo, refOf, sheetPrefix, slotAt } from '~/lib/pointing'
import { bounds, jump, move, single, summarize, type Sel } from '~/lib/selection'
import type { ChartShownAs, Session } from '~/lib/session'
import { NEW_OBJECT_CAP, pictureSize, type PictureImport } from '~/lib/images'
import { insertFrame } from '~/lib/geometry'
import type { Thing } from '~/lib/fits/facts'
import type { ContextMenuOf, Handler, Handlers } from '~/lib/menus/assemble'
import { useMenus, windowFacts } from '~/lib/menus/use-menus'
import { referenceHandlers } from '~/lib/menus/reference-handlers'
import { notYet, frameScrapbook, windowHandlers } from '~/lib/menus/window-handlers'
import { canTurn } from '~/lib/turning'
import { currentFunctionAt } from '~/lib/formula-help'
import { useI18n } from '~/lib/i18n'
import { objectStyleHost } from '~/lib/object-style-host'
import { cellStyleHost } from '~/lib/cell-style-host'
import { sheetArea, styleAt } from '~/lib/cell-styles'
import { styleNamedBy } from '~/lib/named-style'
import type { StyleView } from '~/lib/style-css'
import { objectName } from '~/lib/descriptions'
import { useNameAndDescribe } from '~/lib/use-name-and-describe'
import { selectionAnnouncement } from '~/lib/grid-a11y'
import { hintOf, searchShortcuts } from '~/lib/shortcuts'
import { placeSaid } from '~/lib/objects-list'
import type { PreviewAnswer, SearchMatch } from '~/lib/search'
import { marksFor, NO_MARKS, sheetSearchHost } from '~/lib/sheet-search-host'
import { marksFor as slideMarksFor } from '~/lib/slide-search-host'
import { coversWindow, tabMarks, windowAround, type Reach, type Window } from '~/lib/follow'
import { useTheme } from '~/lib/theme'
import { usePrint } from '~/lib/print/use-print'
import { sheetSource } from '~/lib/print/source'
import type { Axis } from '~/lib/line-sizes'
import DocumentFrame from './DocumentFrame.vue'
import PrintPreview from './PrintPreview.vue'
import SearchPanel from './SearchPanel.vue'
import type { EditState } from './SheetGrid.vue'

const props = defineProps<{ session: Session }>()
const emit = defineEmits<{ leave: [opts?: { startFresh?: boolean }] }>()

const session = props.session
const state = session.state
const { dark, toggle: toggleDark } = useTheme()
// `t` stays this bare (never `i18n.t`): `scripts/extract_i18n.py`'s own regex only recognises an unqualified
// `t(...)` call (`obj.t(...)` is deliberately excluded, the same way `format(...)` is) -- see its docstring.
const { t, locale, choose } = useI18n()
const SIZE = { rows: VIEW_ROWS, cols: VIEW_COLS }

const sel = ref<Sel>(single(0, 0))
const edit = ref<EditState | null>(null)
const pointed = ref(false) // the selection is the last cell range picked with the mouse in a formula
let original = ''
/** computes' own dialogs; the window's (save, share, export, …) are DocumentFrame's. */
const dialog = ref<null | 'sheet' | 'rename' | 'image' | 'names' | 'pivot-new' | 'row-size' | 'col-size' | 'styles' | 'colours' | 'random'>(null)
/** Fonts… ▸ Used by: the style whose editor All Styles… opens with (E3.13). */
const styleToEdit = ref<string | undefined>()
function editStyle(style: string) {
  styleToEdit.value = style
  dialog.value = 'styles'
}
const frame = ref<InstanceType<typeof DocumentFrame> | null>(null)

const EXPORT_FORMATS = [
  { value: 'xlsx', get label() { return t('Excel workbook (.xlsx)') } },
  { value: 'ods', get label() { return t('OpenDocument spreadsheet (.ods)') } },
]
/** A sheet is shown, not a slide (E6.31): only then do the grid, the formula bar and what acts on cells work. */
const sheetShown = computed(() => state.activeSlide === '')
/** The slide view, while a slide is shown (D1473): creates' canvas. */
const canvas = ref<{ focus: () => void; stepObject: (step: 1 | -1) => boolean } | null>(null)
const grid = ref<{
  focus: () => void
  selectObject: (id: string) => void
  showObject: (id: string) => void
  openStyleMenu: (at?: { x: number; y: number }, mode?: 'edit' | 'apply') => void
  selectedObject: () => string | null
  stepObject: (step: 1 | -1) => void
  quarter: (direction: 1 | -1) => Promise<void>
  openRotateBy: () => void
  editText: () => void
  paste: () => Promise<boolean>
  anchorPoint: (row: number, col: number) => { x: number; y: number } | null
  centre: (row: number, col: number) => void
  viewAnchor: () => string
  scrollToAnchor: (anchor: string) => void
} | null>(null)
// "Back where I was" (D1312): the grid says which cell it shows at the top left, and scrolls back to it.
session.setAnchorProvider(() => grid.value?.viewAnchor() ?? null)
onBeforeUnmount(() => session.setAnchorProvider(null))
watch(
  () => state.scrollBack,
  (back) => {
    if (back) void nextTick(() => grid.value?.scrollToAnchor(back.anchor))
  },
)
watch(edit, (now) => {
  if (now) session.clearBack() // typing in a cell: the person went on from where a reference took them
})
const headerMenu = ref<{ axis: Axis; index: number; x: number; y: number } | null>(null)

const readonly = computed(() => lookOnly(state))
/** All Styles… and Palette… open for someone who may only look too (to read them), and say why nothing in them can be
 * changed (UX-69). */
watch(dialog, (open) => {
  if ((open === 'styles' || open === 'colours') && readonly.value) session.tellLookOnly()
})
const b = computed(() => bounds(sel.value))
const sheetNames = computed(() => visibleNames(state.names, state.activeSheet))
/** The Name Box shows the name of the cells that are selected when they are exactly a name's (E6.5), else their address. */
const label = computed(() => {
  if (edit.value) return rangeLabel(edit.value.row, edit.value.col, edit.value.row, edit.value.col)
  return nameAt(state.names, state.activeSheet, b.value.r0, b.value.c0, b.value.r1, b.value.c1)?.name ?? rangeLabel(b.value.r0, b.value.c0, b.value.r1, b.value.c1)
})
const formulaText = computed(() => (edit.value ? edit.value.text : inputOf(session.cell(state.activeSheet, sel.value.row, sel.value.col))))
/** Does a click pick cells for the formula being typed (the caret is where a reference fits)? */
const pointing = computed(() => edit.value !== null && slotAt(edit.value.text, edit.value.caret) !== null)
const summary = computed(() => {
  void state.generation
  return summarize(sel.value, (r, c) => session.cell(state.activeSheet, r, c))
})

// ------------------------------------------------------------------------------ where I am
watch(
  [sel, () => state.activeSheet],
  () => {
    if (state.activeSheet && !edit.value) session.show(state.activeSheet, b.value.r0, b.value.c0, b.value.r1, b.value.c1)
  },
  { deep: true },
)

function select(next: Sel) {
  if (edit.value && pointing.value) return point(next)
  sel.value = next
}

/** Write the cells picked with the mouse into the formula, in place of the previous pick if there is one. */
function point(next: Sel) {
  const e = edit.value!
  const sheet = state.sheets.find((s) => s.id === state.activeSheet)
  const reference = refOf(next, SIZE, state.activeSheet === e.sheet || !sheet ? '' : sheetPrefix(sheet.name))
  const placed = reference === null ? null : pointTo(e.text, e.caret, reference)
  if (!placed) return
  e.text = placed.text
  e.caret = placed.caret
  sel.value = next
  pointed.value = true
  void nextTick(() => putCaret(placed.caret))
}

/** The text being typed keeps the focus, with the caret behind what was picked. */
function putCaret(position: number) {
  const inputs = [...document.querySelectorAll<HTMLInputElement>('input[data-editing]')]
  const target = inputs.find((i) => i === document.activeElement) ?? inputs.find((i) => i.classList.contains('editor')) ?? inputs[0]
  if (!target) return
  target.focus()
  target.setSelectionRange(position, position)
}

function moveBy(dr: number, dc: number, extend: boolean, jumping: boolean) {
  const sheet = state.activeSheet
  sel.value = jumping
    ? jump(sel.value, dr, dc, extend, SIZE, (r, c) => session.cell(sheet, r, c) !== null)
    : move(sel.value, dr, dc, extend, SIZE)
}

/** Everything typed into the Name Box (mock 1): a cell or range to go to, a name to go to, a new word to name the
 * selected cells by, or a name that exists to move to the selection. */
async function goto(text: string) {
  const one = b.value.r0 === b.value.r1 && b.value.c0 === b.value.c1
  if (text.trim().toLowerCase() === label.value.toLowerCase()) return grid.value?.focus() // (nothing was changed)
  const action = nameBoxAction(text, state.activeSheet, state.names, one, parseCell)
  switch (action.kind) {
    case 'cell':
      sel.value = single(action.row, action.col)
      break
    case 'range':
      sel.value = { row: action.row, col: action.col, row2: action.row2, col2: action.col2 }
      break
    case 'goto':
      await selectName(action.name)
      break
    case 'define':
    case 'redefine':
      return openDefine(action)
    case 'problem':
      session.notice(action.message, 'warning')
      break
  }
  grid.value?.focus()
}

/** What Edit ▸ Reference in Chat points at: the object selected, else the named range the selection is exactly, else the
 * sheet. */
function thingInFocus(): string | undefined {
  if (state.activeSlide) return state.selected ?? state.activeSlide
  const selected = grid.value?.selectedObject()
  if (selected) return selected
  const named = nameAt(state.names, state.activeSheet, b.value.r0, b.value.c0, b.value.r1, b.value.c1)
  return named?.id ?? (state.activeSheet || undefined)
}

/** Select the cells of a name, on the sheet they are on. */
async function selectName(name: NameInfo) {
  const g = name.region
  if (!g) return
  if (g.sheet !== state.activeSheet || !sheetShown.value) await pickTab(g.sheet, 'sheet')
  sel.value = { row: g.row0, col: g.col0, row2: g.row1, col2: g.col1 }
}

// ------------------------------------------------------------------------------ completing names and columns (E6.5, mock 5)
// While a formula is typed, the names (and, after `Table[`, the columns) that fit what is typed are listed under the
// formula bar. Tab takes the marked one, the arrows move the mark, Esc closes the list; Enter still ends the edit, so a
// formula can always be finished without the list in the way.
const completion = computed(() => (edit.value ? completionsAt(edit.value.text, edit.value.caret, sheetNames.value, edit.value.sheet) : null))
const choice = ref(0)
const closed = ref(false) // Esc closed the list for what is typed so far
watch(completion, (now, before) => {
  choice.value = 0
  if (!now || now.from !== before?.from) closed.value = false
})
const completing = computed(() => (completion.value && !closed.value ? completion.value : null))

function takeCompletion(item?: Completion) {
  const found = completion.value
  const e = edit.value
  const picked = item ?? found?.items[choice.value]
  if (!found || !e || !picked) return
  const next = applyCompletion(e.text, e.caret, found, picked)
  e.text = next.text
  e.caret = next.caret
  pointed.value = false
  void nextTick(() => putCaret(next.caret))
}
function onCompletionKey(event: KeyboardEvent) {
  const open = completing.value
  if (!open) return
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    choice.value = (choice.value + (event.key === 'ArrowDown' ? 1 : open.items.length - 1)) % open.items.length
  } else if (event.key === 'Tab' && !event.shiftKey) {
    takeCompletion()
  } else if (event.key === 'Escape') {
    closed.value = true
  } else {
    return
  }
  event.preventDefault()
  event.stopPropagation()
}
watch(completing, (now) => {
  if (now) window.addEventListener('keydown', onCompletionKey, true)
  else window.removeEventListener('keydown', onCompletionKey, true)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onCompletionKey, true))

// ------------------------------------------------------------------------------ names, tables and queries (E6.5)
const defining = ref<{ x: number; y: number; name: string; existing: NameInfo | null; region: NameRegion; refersTo: string; headerGuess: boolean } | null>(null)
const tableMenu = ref<{ table: NameInfo; offset: number; x: number; y: number } | null>(null)
const sqlEditor = ref<{ row: number; col: number; x: number; y: number; query: string; resultName: string } | null>(null)
const note = ref<{ x: number; y: number; row: number; col: number; kind: 'spill' | 'blocked' | 'sql'; from: string; detail: string } | null>(null)

const sheetName = (id: string) => state.sheets.find((s) => s.id === id)?.name ?? ''
const scopeName = (scope: string | null) => (scope === null ? t('Workbook') : sheetName(scope) || t('Sheet'))

function openDefine(action: Extract<NameBoxAction, { kind: 'define' | 'redefine' }>) {
  if (readonly.value) return session.tellLookOnly()
  const box = document.querySelector<HTMLInputElement>('input[aria-label="cell"]')?.getBoundingClientRect()
  const region: NameRegion = { sheet: state.activeSheet, row0: b.value.r0, col0: b.value.c0, row1: b.value.r1, col1: b.value.c1 }
  const rows = Math.min(2, b.value.r1 - b.value.r0 + 1)
  const kinds: (string | null)[][] = []
  const texts: string[][] = []
  for (let r = 0; r < rows; r++) {
    kinds.push([])
    texts.push([])
    for (let c = b.value.c0; c <= b.value.c1; c++) {
      const one = session.cell(state.activeSheet, b.value.r0 + r, c)
      kinds[r]!.push(one?.t ?? null)
      texts[r]!.push(one === null ? '' : String(one.v))
    }
  }
  defining.value = {
    x: box?.left ?? 12,
    y: (box?.bottom ?? 80) + 6,
    name: action.kind === 'define' ? action.name : action.name.name,
    existing: action.kind === 'redefine' ? action.name : null,
    region,
    refersTo: `${sheetName(state.activeSheet)}!${rangeLabel(region.row0, region.col0, region.row1, region.col1)}`,
    headerGuess: guessHeader(kinds, texts),
  }
}

async function define(draft: NameDraft) {
  if (await session.defineName(draft)) {
    defining.value = null
    grid.value?.focus()
  }
}

function openTableMenu(table: NameInfo, offset: number, x: number, y: number) {
  tableMenu.value = { table, offset, x, y }
}
async function pickPurpose(offset: number | null, purpose: Purpose) {
  const open = tableMenu.value
  tableMenu.value = null
  if (open) await session.defineName(withPurpose(open.table, offset, purpose))
}

// ------------------------------------------------------------------------------ pivot tables (E6.30, D624)
// A pivot table is a name with a place (`state.pivots`); the entries of Tools that work on one are off while the cursor
// is not in one. The field panel floats like Search & replace; the dialogs are made on demand.
const pivotHere = computed(() => (!sheetShown.value ? null : pivotAt(state.pivots, state.activeSheet, sel.value.row, sel.value.col)))
const pivotPanelName = ref<string | null>(null)
const panelPivot = computed(() => state.pivots.find((p) => p.name === pivotPanelName.value) ?? null)
const pivotValue = ref<{ name: string; index: number } | null>(null)
const pivotSqlName = ref<string | null>(null)
const pivotDeleteName = ref<string | null>(null)
const pivotMembersOf = ref<{ name: string; field: string } | null>(null)
watch(panelPivot, (now) => {
  if (now === null) pivotPanelName.value = null // deleted, here or by somebody else
})

function openPivotNew() {
  if (readonly.value) return session.tellLookOnly()
  dialog.value = 'pivot-new'
}
async function pivotCreated(name: string, sheet: string) {
  if (sheet !== state.activeSheet || !sheetShown.value) await pickTab(sheet, 'sheet')
  pivotPanelName.value = name
}
/** Pivot Fields: shows the panel for the pivot the cursor is in, or hides it. */
function togglePivotFields() {
  if (panelPivot.value) {
    pivotPanelName.value = null
    return grid.value?.focus()
  }
  if (!pivotHere.value) return session.notice(t('Put the cursor in a pivot table first.'), 'warning')
  pivotPanelName.value = pivotHere.value.name
}
function openPivotValue(index?: number) {
  const pivot = pivotHere.value ?? panelPivot.value
  if (!pivot || readonly.value) return
  let at = index
  if (at === undefined) {
    const g = pivot.region
    const texts: string[] = []
    if (g && pivotHere.value) for (let r = 0; r < pivot.header_rows; r++) texts.push(String(session.cell(state.activeSheet, g.row0 + r, sel.value.col)?.v ?? ''))
    at = valueIndexFor(pivot, texts) ?? undefined
  }
  if (at === undefined) return session.notice(t('This pivot table has no value field yet. Put a field into Values.'), 'warning')
  pivotValue.value = { name: pivot.name, index: at }
}
function openPivotSql() {
  const pivot = pivotHere.value ?? panelPivot.value
  if (pivot) pivotSqlName.value = pivot.name
}
function openPivotDelete() {
  const pivot = pivotHere.value
  if (pivot && !readonly.value) pivotDeleteName.value = pivot.name
}

/** The cell the SQL editor writes to: the active cell, or the cell of the query that fills it when it is a part of a
 * result — with what is already in it. */
function openSql(at?: { row: number; col: number }) {
  if (readonly.value) return session.tellLookOnly()
  let row = at?.row ?? sel.value.row
  let col = at?.col ?? sel.value.col
  const here = session.cell(state.activeSheet, row, col)
  if (here?.spill && here.from) [row, col] = here.from
  const content = session.cell(state.activeSheet, row, col)
  const place = grid.value?.anchorPoint(row, col)
  const owned = state.names.find((n) => n.anchor?.sheet === state.activeSheet && n.anchor.row === row && n.anchor.col === col)
  note.value = null
  sqlEditor.value = {
    row,
    col,
    x: place?.x ?? 120,
    y: place?.y ?? 140,
    query: queryOfFormula(content?.f) ?? '',
    resultName: owned?.name ?? '',
  }
}

/** What to say about the active cell when it is a part of a query result or a query's failure (mock 5). */
function noteFor(row: number, col: number) {
  const content = session.cell(state.activeSheet, row, col)
  note.value = null
  if (!content || edit.value) return
  const place = grid.value?.anchorPoint(row, col)
  if (!place) return
  const kind = content.spill ? 'spill' : content.t === 'error' && content.v === '#SPILL!' ? 'blocked' : content.t === 'error' && content.v === '#SQL!' ? 'sql' : null
  if (kind === null) return
  const from = content.from ? cellLabel(content.from[0], content.from[1]) : cellLabel(row, col)
  note.value = { ...place, row, col, kind, from, detail: content.d ?? '' }
}
watch([() => sel.value.row, () => sel.value.col, () => state.activeSheet], ([row, col]) => noteFor(row, col))
const noteView = computed(() => {
  const n = note.value
  if (!n) return null
  if (n.kind === 'spill') return { kind: 'spill' as const, from: n.from }
  if (n.kind === 'blocked') {
    const blocker = blockerOf(n.detail, parseCell)
    return { kind: 'blocked' as const, detail: n.detail, blocker: blocker ? cellLabel(blocker[0], blocker[1]) : null }
  }
  return { kind: 'sql' as const, detail: n.detail, mend: didYouMean(n.detail, state.names) }
})
function noteSelectBlocker() {
  const found = blockerOf(note.value?.detail ?? '', parseCell)
  note.value = null
  if (found) sel.value = single(found[0], found[1])
  grid.value?.focus()
}
async function noteUseWord() {
  const n = note.value
  const mend = noteView.value?.kind === 'sql' ? noteView.value.mend : null
  const query = n ? queryOfFormula(session.cell(state.activeSheet, n.row, n.col)?.f) : null
  note.value = null
  if (!n || !mend || query === null) return
  const owned = state.names.find((x) => x.anchor?.sheet === state.activeSheet && x.anchor.row === n.row && x.anchor.col === n.col)
  await session.defineSql(state.activeSheet, n.row, n.col, replaceWord(query, mend.wrong, mend.right), owned?.name ?? null)
}
/** Copy the whole result a spilled cell belongs to as tab-separated values (what a paste elsewhere takes). */
async function noteCopyValues() {
  const n = note.value
  note.value = null
  const owner = n ? session.cell(state.activeSheet, n.row, n.col)?.from : undefined
  const name = owner ? state.names.find((x) => x.anchor?.row === owner[0] && x.anchor.col === owner[1] && x.anchor.sheet === state.activeSheet) : undefined
  const g = name?.region
  if (!g) return session.notice(t('This result has no name to take its cells from: select them and copy (Ctrl+C).'), 'info')
  const rows: string[] = []
  for (let r = g.row0; r <= Math.min(g.row1, g.row0 + 10_000); r++) {
    const line: string[] = []
    for (let c = g.col0; c <= g.col1; c++) line.push(show(session.cell(g.sheet, r, c)))
    rows.push(line.join('\t'))
  }
  try {
    await navigator.clipboard.writeText(rows.join('\n'))
    session.notice(t('Copied the result as values.'), 'info')
  } catch {
    session.notice(t('The browser did not allow copying.'), 'warning')
  }
}

// ------------------------------------------------------------------------------ editing
async function beginEdit(initial?: string) {
  if (edit.value) return
  if (readonly.value) return session.tellLookOnly()
  const { row, col } = sel.value
  if (session.cell(state.activeSheet, row, col)?.spill) return noteFor(row, col) // (part of a query result: say so)
  original = inputOf(session.cell(state.activeSheet, row, col))
  const text = initial ?? original
  pointed.value = false
  edit.value = { sheet: state.activeSheet, row, col, text, caret: text.length }
  if (!(await session.beginEdit(state.activeSheet, row, col))) edit.value = null
}

async function commit(dir: 'down' | 'up' | 'right' | 'left' | 'none' = 'none') {
  const e = edit.value
  if (!e) return
  edit.value = null
  state.activeSheet = e.sheet // (a formula may have been typed while looking at another sheet)
  const delta = { down: [1, 0], up: [-1, 0], right: [0, 1], left: [0, -1], none: [0, 0] }[dir]
  sel.value = move(single(e.row, e.col), delta[0]!, delta[1]!, false, SIZE)
  grid.value?.focus()
  if (e.text !== original) await session.setCells(e.sheet, [{ row: e.row, col: e.col, input: e.text }])
  await session.endEdit()
}

async function cancel() {
  if (!edit.value) return
  state.activeSheet = edit.value.sheet
  edit.value = null
  grid.value?.focus()
  await session.endEdit()
}

function updateText(text: string) {
  if (!edit.value) return
  edit.value.text = text
  pointed.value = false
}

function moveCaret(position: number) {
  if (edit.value) edit.value.caret = position
}

// ------------------------------------------------------------------------------ in-context function help (E13.5)
// While a formula is typed, the formula bar shows the signature and a short example of the function the caret is
// inside of — the one piece of "help in context" this iteration builds; "Help on this" and hovering a menu item
// wait for the action manifest itself (E5.1), which is not built yet.
const currentFunctionName = computed(() => (edit.value ? currentFunctionAt(edit.value.text, edit.value.caret) : null))
const formulaHelp = ref<{ signature: string; help: string } | null>(null)
watch(currentFunctionName, async (name) => {
  if (!name) {
    formulaHelp.value = null
    return
  }
  const found = await session.functionHelp(name)
  if (currentFunctionName.value !== name) return // the caret moved again before the server answered
  formulaHelp.value = found === false ? null : found
})
/** The help text's first worked example (after the blank line that separates it from the description), if there
 * is one — core functions (`IF`, `XLOOKUP`, ...) have no `Example`s to draw one from, only the description. */
const formulaExample = computed(() => formulaHelp.value?.help.split('\n\n')[1]?.split('\n')[0] ?? '')

async function clearSelection() {
  if (readonly.value) return session.tellLookOnly()
  const cells = session.filledIn(state.activeSheet, b.value.r0, b.value.c0, b.value.r1, b.value.c1)
  if (cells.length) await session.setCells(state.activeSheet, cells.map(([row, col]) => ({ row, col, input: '' })))
}

async function paste(rows: string[][]) {
  if (readonly.value) return session.tellLookOnly()
  const cells = rows.flatMap((line, i) => line.map((input, j) => ({ row: b.value.r0 + i, col: b.value.c0 + j, input })))
  if (!cells.length) return
  if (cells.length > 10_000) return session.notice(t('That is too much to paste at once (at most 10,000 cells).'), 'warning')
  if (cells.some((c) => c.row >= VIEW_ROWS || c.col >= VIEW_COLS)) return session.notice(t('That does not fit on the sheet.'), 'warning')
  if (await session.setCells(state.activeSheet, cells)) {
    const last = cells[cells.length - 1]!
    sel.value = { row: b.value.r0, col: b.value.c0, row2: last.row, col2: last.col }
  }
}

/** Edit ▸ Paste / Paste as plain text, from a menu click rather than the grid's own native `paste` DOM event
 * (`@paste="paste"` below) — same destination (`paste(rows)`, which already knows where the selection is and checks
 * its bounds), only the source of the text differs: the Clipboard API instead of a browser paste event's data. */
async function pasteFromClipboard() {
  if (await grid.value?.paste()) return // a picture that was cut or copied (D1229)
  const read = await readClipboardText()
  if ('refused' in read) return pasteRefusedNotice((text, kind) => session.notice(text, kind)) // (plain HTTP: only Ctrl+V, UX-142)
  if (read.text) await paste(read.text.split('\n').map((line) => line.split('\t')))
}

// ------------------------------------------------------------------------------ sheets, rows, columns
async function pickSheet(id: string) {
  if (edit.value && !pointing.value) await commit('none') // (a formula being typed can point at another sheet)
  state.activeSheet = id
  sel.value = single(0, 0)
  pointed.value = false
}

/** `FooterBar`'s `pick`: a sheet tab behaves exactly as before; a slide is shown with nothing selected on it (D1473). */
async function pickTab(id: string, kind: 'sheet' | 'slide') {
  if (edit.value && !pointing.value) await commit('none')
  await session.showSlide(kind === 'slide' ? id : '')
  if (kind === 'sheet') await pickSheet(id)
}

/** A reference in the chat took the view to a thing (E5.20): a named range is selected, on the sheet it is on. */
watch(
  () => state.pointed,
  (pointed) => {
    if (!pointed) return
    const named = state.names.find((n) => n.id === pointed.id)
    if (named) void selectName(named) // a named range: its cells are selected, on the sheet they are on (D552)
  },
)

/** The tab shown (a sheet or a slide) and the name it has, for the rename dialog (E6.24, D550). */
const shownTab = computed(() => {
  const id = state.activeSlide || state.activeSheet
  const found = state.tabs.find((x) => x.id === id)
  return found ? { id, name: found.name } : null
})
const renaming = ref<{ id: string; name: string } | null>(null)
function askRename(id?: string) {
  const tab = id ? (state.tabs.find((x) => x.id === id) ?? null) : shownTab.value
  if (!tab || readonly.value) return
  renaming.value = { id: tab.id, name: tab.name }
  dialog.value = 'rename'
}
async function rename(name: string) {
  const target = renaming.value
  dialog.value = null
  renaming.value = null
  if (target && name !== target.name) await session.renameThing(target.id, name)
}

async function addSheet(name: string) {
  dialog.value = null
  await session.addSheet(name)
  sel.value = single(0, 0)
}

async function structure(axis: 'row' | 'col', insert: boolean, after = false) {
  if (readonly.value) return session.tellLookOnly()
  const first = axis === 'row' ? b.value.r0 : b.value.c0
  const last = axis === 'row' ? b.value.r1 : b.value.c1
  const count = last - first + 1
  await session.structure(state.activeSheet, axis, insert, insert && after ? last + 1 : first, count)
}

const styleHost = objectStyleHost({
  get readOnly() {
    return session.readOnly
  },
  get styles() {
    return session.styleViews()
  },
  get roles() {
    return state.palette?.roles ?? []
  },
  get readings() {
    return state.palette?.readings ?? []
  },
  get selected() {
    const id = grid.value?.selectedObject() ?? null
    return id ? state.objects[id] ?? null : null
  },
  get model() {
    return state.styleModel
  },
  get bodies() {
    return session.bodies()
  },
  applyStyle: (targets, style, slot) => session.applyStyle(targets, style, slot),
  changeStyle: (style, edit) => session.changeStyle(style, edit),
  deviateStyle: (parent, targets, slot, edit) => session.deviateStyle(parent, targets, slot, edit),
  renameStyle: (style, name) => session.renameStyle(style, name),
  checkCss: (text) => session.checkCss(text),
  setRole: (role, colour) => session.setRole(role, colour),
})

/** The selected cells as a style host (E6.13, D311): what the Format menu, the quick list, the popover at the active
 * cell and the All styles dialog style while no object is selected. */
const cellHost = cellStyleHost({
  get readOnly() {
    return session.readOnly
  },
  get styles() {
    return session.styleViews()
  },
  get roles() {
    return state.palette?.roles ?? []
  },
  get readings() {
    return state.palette?.readings ?? []
  },
  get model() {
    return state.styleModel
  },
  get sheet() {
    return state.activeSheet
  },
  get area(): [number, number, number, number] | null {
    if (!state.activeSheet || !sheetShown.value || objectSelected.value) return null
    return sheetArea([b.value.r0, b.value.c0, b.value.r1, b.value.c1], SIZE)
  },
  get anchor() {
    return { row: sel.value.row, col: sel.value.col }
  },
  ranges: () => session.cellStyles(state.activeSheet),
  uses: () => state.styleUses,
  applyStyle: (targets, style, slot) => session.applyStyle(targets, style, slot),
  changeStyle: (style, edit) => session.changeStyle(style, edit),
  deviateStyle: (parent, targets, slot, edit) => session.deviateStyle(parent, targets, slot, edit),
  renameStyle: (style, name) => session.renameStyle(style, name),
  clearCellStyle: (sheet, range, slot) => session.clearCellStyle(sheet, range, slot),
  checkCss: (text) => session.checkCss(text),
  setRole: (role, colour) => session.setRole(role, colour),
})

/** Whether a floating object is selected: then it, not the cells, is what the menus style (D209). The grid keeps
 * the selection; this mirrors it so that the menus follow it. */
const objectSelected = ref(false)
/** The host the menus use: the selected object's, or the selected cells'. */
const activeHost = computed(() => (objectSelected.value ? styleHost : cellHost))

/** Edit this style… at the active cell, or beside the selected object (D300, D302). */

// ------------------------------------------------------------------------------ Search & replace (E5.15)
// The panel is one component for the three apps; this is the sheet's side of it: where it can look, how a match is
// named and gone to, and the marks the grid draws for what it found.
const searchOpen = ref(false)
const searchReplace = ref(false)
const searchPanel = ref<{ focus: () => void; openReplace: () => void } | null>(null)
const searchView = ref<{ matches: SearchMatch[]; current: number | null; preview: PreviewAnswer | null }>({ matches: [], current: null, preview: null })
const searchHost = sheetSearchHost({
  session,
  selection: () => sel.value,
  goTo: (sheet, row, col) => void goToCell(sheet, row, col),
  goToSlide: (slide) => void pickTab(slide, 'slide'),
  t,
})
/** Show a match: its sheet, and the cell selected so that the grid scrolls to it. The panel keeps the focus. */
/** While replaying, a view that follows goes to what the step touched: the sheet (the session switched it) and the cell,
 * moving only if it is out of sight, and then to the middle of the grid (E5.19, D551, D553). */
watch(
  () => state.replay?.focus,
  async (focus) => {
    if (!focus || !state.replay?.follow) return
    const first = focus.find((r) => r.kind === 'cells')
    if (first?.kind !== 'cells') return
    await nextTick()
    grid.value?.centre(first.range.first.row, first.range.first.col)
  },
)
async function goToCell(sheet: string, row: number, col: number) {
  if (sheet !== state.activeSheet || !sheetShown.value) await pickTab(sheet, 'sheet')
  sel.value = single(row, col)
}
function openSearch(replace = false) {
  if (!chartPanel.value?.isChanged()) chartOpen.value = false
  searchOpen.value = true
  searchReplace.value = replace && !readonly.value
  void nextTick(() => (replace && !readonly.value ? searchPanel.value?.openReplace() : searchPanel.value?.focus()))
}
function closeSearch() {
  searchOpen.value = false
  searchReplace.value = false
  searchView.value = { matches: [], current: null, preview: null }
  grid.value?.focus()
}
const searchMarks = computed(() =>
  searchOpen.value && state.activeSheet
    ? marksFor(searchView.value.matches, state.activeSheet, searchView.value.current, searchView.value.preview)
    : NO_MARKS,
)
/** What the slide view draws of a search: the matches in the words of its objects (UX-72). */
const slideMarks = computed(() => (searchOpen.value && state.activeSlide ? slideMarksFor(searchView.value.matches, searchView.value.current, state.activeSlide) : []))

// ------------------------------------------------------------------------------ random numbers, alternatives, following (E6.21–E6.23)
// Chords are by physical key (`code`): with Alt held, the character a key types differs by layout and platform.

// ------------------------------------------------------------------------------ what a screen reader is told of the selection (UX-02)
// The active cell speaks for itself (`aria-activedescendant` on the grid); a block of cells, a whole row or column and
// a floating object do not, so they are said here, in a polite live region — a moment after the selection settles, so
// that dragging a range across a screen says its final size once and not every step on the way.
const announcement = ref('')
let announceTimer: ReturnType<typeof setTimeout> | undefined
function say() {
  const id = objectSelected.value ? grid.value?.selectedObject() : null
  const object = id ? state.objects[id] : undefined
  announcement.value = object ? t('Selected: {name}', { name: objectName(object) }) : (selectionAnnouncement(sel.value, VIEW_ROWS, VIEW_COLS) ?? '')
  // a cell of a pivot table says what it is there (BITV): the colours alone would not
  const pivot = pivotHere.value
  const role = pivot && !object ? roleAt(pivot, sel.value.row, sel.value.col) : null
  if (role && pivot) announcement.value = `${announcement.value} · ${t('{name}: {role}', { name: pivot.name, role: roleLabel(role) })}`
}
watch([sel, objectSelected], () => {
  clearTimeout(announceTimer)
  announceTimer = setTimeout(say, 300)
})
onBeforeUnmount(() => clearTimeout(announceTimer))

// ------------------------------------------------------------------------------ Name & describe (D1317, BITV 1.1.1)
/** Format ▸ Name & describe…, Ctrl+Alt+D: for the selected floating object, or for the cells selected: a named range is
 * described under its name, cells that have none are asked for one first. */
const nameDialog = useNameAndDescribe(session, () => grid.value?.focus())
function openDescribe() {
  if (readonly.value) return session.tellLookOnly()
  // on a slide tab: its selected object, or the slide itself; the cells of a sheet are not on it (UX-135)
  if (state.activeSlide) return void nameDialog.open(state.selected ?? state.activeSlide)
  const id = grid.value?.selectedObject()
  if (id && state.objects[id]) return void nameDialog.open(id)
  const { r0, c0, r1, c1 } = b.value
  const named = nameAt(state.names, state.activeSheet, r0, c0, r1, c1)
  if (named) return void nameDialog.open(named.id)
  nameDialog.openRange({ sheet: state.activeSheet, row0: r0, col0: c0, row1: r1, col1: c1 })
}
/** Edit ▸ Select Next / Previous Object (Ctrl+Alt+PageDown / PageUp, D1740): the keyboard's way to a floating object,
 * front first, on the sheet or the slide shown. */
function stepObject(step: 1 | -1) {
  if (state.activeSlide) canvas.value?.stepObject(step)
  else grid.value?.stepObject(step)
}
/** Where the one selected object lies in its stack, for the status line (D1740). */
const objectPlace = computed(() => {
  const id = state.activeSlide ? state.selected : (grid.value?.selectedObject() ?? null)
  return placeSaid(t, id ? session.stackPlace(id) : null)
})

// File ▸ Print… (E6.19): the preview takes the place of the sheet. What is printed is the sheet or slide shown, the
// selection of it, or the whole workbook (D1001–D1004); the bar's choices live in `lib/print/source.ts`.
const { printing, preview, open: openPrint, close: closePrint} = usePrint(session, () => grid.value?.focus())
const printSource = sheetSource(session, {
  shown: () => (state.activeSlide ? { kind: 'slide', id: state.activeSlide } : { kind: 'sheet', id: state.activeSheet }),
  selection: () => {
    const b = bounds(sel.value)
    return [b.r0, b.c0, b.r1, b.c1]
  },
})

// The keys with rules of their own; every menu entry's key comes from the definition (`DocumentFrame`, D1604).
const extraShortcuts = [
  ...searchShortcuts({ find: () => openSearch(), replace: () => openSearch(true), canReplace: () => !readonly.value }),
]

/** Where the cell menu is open (right click on a cell), and the outcomes popover (which cell, at which point). */
const cellMenu = ref<{ x: number; y: number } | null>(null)
/** The cell last pressed for its menu: what "Apply style" acts on, whatever else is selected (D1927). */
const pressed = ref<{ sheet: string; row: number; col: number } | null>(null)
/** The style the text of the cell pressed for its menu names, which the menu offers first (E6.33 slice C, D1927). */
const namedStyle = computed(() => {
  const at = pressed.value
  if (!at || readonly.value) return null
  const has = styleAt(state.cellStyles[at.sheet] ?? [], at.row, at.col, 'box').style
  return styleNamedBy(session.cell(at.sheet, at.row, at.col), state.styles as Record<string, StyleView>, has)
})
const outcomes = ref<{ row: number; col: number; x: number; y: number } | null>(null)
/** Following a computation: the cell under the cursor is the one followed, so selecting another one moves the lights. */
const following = ref(false)
const reach = ref<Reach>('group')
let asked: Window | null = null
let view = { r0: 0, r1: 0, c0: 0, c1: 0 }

const activeContent = computed(() => {
  void state.generation
  return session.cell(state.activeSheet, sel.value.row, sel.value.col)
})
/** "Outcomes" is for a cell that has alternatives or a result of them (or of random numbers). */
const hasOutcomes = computed(() => !!(activeContent.value?.alts || activeContent.value?.out))

async function resample() {
  if (readonly.value) return session.tellLookOnly()
  await session.resample()
}
function openRandom() {
  if (state.activeSheet && sheetShown.value) dialog.value = 'random'
}
function openOutcomes(at?: { x: number; y: number }) {
  if (!hasOutcomes.value) return session.notice(t('This cell has no alternatives and does not depend on any.'), 'info')
  const box = grid.value?.anchorPoint(sel.value.row, sel.value.col)
  outcomes.value = { row: sel.value.row, col: sel.value.col, x: at?.x ?? box?.x ?? 120, y: at?.y ?? (box ? box.y + 24 : 160) }
}
function insertRandom(formula: string) {
  dialog.value = null
  void session.setCells(state.activeSheet, [{ row: sel.value.row, col: sel.value.col, input: formula }]) // (the server's formula already starts with "=")
}

function followNow(force = false) {
  if (!following.value || !state.activeSheet || !sheetShown.value) return
  if (!force && asked && coversWindow(asked, view) && state.trace?.row === sel.value.row && state.trace?.col === sel.value.col && state.trace?.reach === reach.value) return
  asked = windowAround(view, VIEW_ROWS, VIEW_COLS)
  void session.follow(state.activeSheet, sel.value.row, sel.value.col, reach.value, asked)
}
function toggleFollow() {
  if (following.value) return stopFollowing()
  if (!state.activeSheet || !sheetShown.value) return
  following.value = true
  followNow(true)
}
function stopFollowing() {
  following.value = false
  asked = null
  session.unfollow()
}
function setReach(next: Reach) {
  reach.value = next
  followNow(true)
}
function seen(next: { r0: number; r1: number; c0: number; c1: number }) {
  view = next
  followNow()
}
watch([() => sel.value.row, () => sel.value.col, () => state.activeSheet], () => followNow(true))
function onFollowKey(event: KeyboardEvent) {
  if (event.key === 'Escape' && !edit.value && !dialog.value && !outcomes.value && !cellMenu.value && !searchOpen.value) stopFollowing()
}
watch(following, (now) => {
  if (now) window.addEventListener('keydown', onFollowKey)
  else window.removeEventListener('keydown', onFollowKey)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onFollowKey))
const marks = computed(() => tabMarks(state.trace))

/** Put the colours the document started with back, as the server itself states them. */
async function resetPalette() {
  const started = state.palette?.builtin ?? []
  if (started.length && (await session.replacePalette(started))) dialog.value = null
}

// Row/column header menu (mockup 1): SheetGrid.vue already made sure the selection covers the header that was pressed,
// so `b` (above) is the right range for what its entries do (the definition's `row-header` and `column-header`).
function openHeaderMenu(axis: Axis, index: number, x: number, y: number) {
  headerMenu.value = { axis, index, x, y }
}

// ------------------------------------------------------------------------------ images (E6.17)
/** Anchor a new image at the current selection's top-left cell, sized to keep its own aspect (the server rejects
 * any other size for an image, within one pixel — mirrors creates' `insertFrame('image', aspect, …)`) and no bigger
 * than 420 × 240 or the picture itself (the owner, 2026-11-19). */
function anchorForImage(aspect: number, natural?: PictureImport['natural']) {
  return { row: b.value.r0, col: b.value.c0, ...pictureSize(aspect, NEW_OBJECT_CAP.h, NEW_OBJECT_CAP.w, natural) }
}
// What the scrapbook needs of the workbook (E16.7, D1108): the cells selected, a range to go to, sharing a copy.
const scrapbookHost = sheetsScrapbookHost(session, {
  selected: () => b.value,
  select: async (range) => {
    await goToCell(range.sheet, range.r0, range.c0)
    sel.value = { row: range.r0, col: range.c0, row2: range.r1, col2: range.c1 }
    grid.value?.focus()
  },
  showSlide: (id) => pickTab(id, 'slide'),
  paste: (rows) => paste(rows),
  insertPicture: (picture, aspect) => addPicture(picture, aspect),
})

function addPicture(picture: PictureImport, aspect: number): Promise<string | null> {
  if (state.activeSlide) return session.addImage({ ...picture, fit: true }, insertFrame('image', aspect, slideCount.value, picture.natural))
  return session.addImage({ ...picture, fit: true }, anchorForImage(aspect, picture.natural))
}

// ------------------------------------------------------------------------------ a slide's tools (E6.31): creates' bar, without Present
const slideCount = computed(() => session.slideObjects(state.activeSlide).length)
async function addSlideText() {
  if (await session.addText(insertFrame('text', null, slideCount.value))) canvas.value?.focus()
}
async function addSlideShape(id: string) {
  const outline = state.library.find((x) => x.id === id) ?? state.shapes[id]
  if (await session.addShape(id, insertFrame('shape', outline?.aspect ?? null, slideCount.value))) canvas.value?.focus()
}
/** Why Insert ▸ Text Box and ▸ Shape do nothing here: they go on a slide tab, not on a sheet. */
function onSlideOnly(): string | null {
  return state.activeSlide ? null : t('Text boxes and shapes go on a slide: show a slide tab first.')
}
async function removeFromSlide() {
  if (state.selected && (await session.removeObject(state.selected))) canvas.value?.focus()
}

/** Insert ▸ Container ▸ …: a container of the chosen type where the selection starts (D560), ready to be written in. */
async function addContainer(type: string) {
  const id = await session.addContainer(type, { row: b.value.r0, col: b.value.c0, w: NEW_OBJECT_CAP.w, h: NEW_OBJECT_CAP.h })
  if (!id) return
  grid.value?.selectObject(id)
  grid.value?.focus()
}

function imageInserted(id: string) {
  dialog.value = null
  if (state.activeSlide) return canvas.value?.focus()
  grid.value?.selectObject(id)
  grid.value?.focus()
}

// ------------------------------------------------------------------------------ charts (E6.6)
const CHART_HEIGHT = 300 // pixels; a chart has no aspect of its own to keep, so this default is just a size
const CHART_WIDTH = 480

/** Anchor a new chart's floating object at the current selection's top-left cell — same corner as the data it
 * charts, same precedent as `anchorForImage`; moving it off the data afterwards is a drag away. */
function anchorForChart() {
  return { row: b.value.r0, col: b.value.c0, w: CHART_WIDTH, h: CHART_HEIGHT }
}

// Insert ▸ Chart… opens a panel beside the sheet (D1865); another panel closes it unless the person changed something.
const chartOpen = ref(false)
const chartPanel = ref<{ isChanged: () => boolean; focus: () => void; stay: () => void } | null>(null)
/** The chart the panel changes (D1876), `null` for a new one. There is one panel: it stays with what somebody changed. */
const chartChanged = ref<{ object: string; chart: string } | null>(null)
function openChartPanel() {
  showChartPanel(null)
}
/** "Chart…" of a chart: the panel, filled in. */
function changeChart(object: string) {
  const chart = state.objects[object]?.ref
  if (chart) showChartPanel({ object, chart })
}
function showChartPanel(change: { object: string; chart: string } | null) {
  if (chartOpen.value && chartChanged.value?.object === change?.object) return chartPanel.value?.focus()
  if (chartOpen.value && chartPanel.value?.isChanged()) return chartPanel.value.stay()
  chartChanged.value = change
  chartOpen.value = true
}
function closeChartPanel() {
  chartOpen.value = false
  if (state.activeSlide) return canvas.value?.focus()
  grid.value?.focus()
}

/** Insert ▸ Chart… made a chart (E6.31, D1475): a new slide is shown with nothing selected on it, a chart on the slide
 * shown or on the sheet is selected. */
async function chartInserted(made: { object: string; slide: string | null }, showAs: ChartShownAs) {
  chartOpen.value = false
  if (showAs === 'slide' && made.slide) return pickTab(made.slide, 'slide')
  if (showAs === 'on_slide') {
    await session.select(made.object)
    return canvas.value?.focus()
  }
  grid.value?.selectObject(made.object)
  grid.value?.focus()
}

/** The object menu's "Move to Slide" (E6.31, D1475): the chart goes onto a new slide, which is shown. */
async function moveToSlide(object: string) {
  const slide = await session.moveToSlide(object)
  if (slide) await pickTab(slide, 'slide')
}

/** The object menu's "Move to Sheet" (UX-119, D1869): the sheet is shown with the chart selected and in view. */
async function moveToSheet(object: string) {
  const sheet = await session.moveToSheet(object)
  if (!sheet) return
  await session.select(null) // (it is let go of as an object of the slide, which may be gone already)
  await pickTab(sheet, 'sheet')
  await nextTick() // (the grid takes the place of the slide)
  grid.value?.showObject(object)
  grid.value?.focus()
}

// ------------------------------------------------------------------------------ menus (D1644)
// The menus and context menus are the definition's (`menus.generated.ts`); what is true now says what fits (`fits/`),
// and these handlers say what each entry does here.
function ask(text: string) {
  frame.value?.ask(text)
}

/** Does any cell that has been loaded hold a random number or an alternative, or depend on one? (E6.21–E6.23) */
const randomNumbers = computed(() => {
  void state.generation
  for (const cells of Object.values(state.cells)) for (const content of cells.values()) if (content?.alts || content?.out) return true
  return false
})

/** What is selected, for what fits (D1601): an object on the slide or the sheet, else the cells. */
function selectionNow(): Thing[] {
  const id = state.activeSlide ? state.selected : objectSelected.value ? grid.value?.selectedObject() : null
  const kind = id ? state.objects[id]?.kind : undefined
  if (kind) return [{ kind: 'object', holdsText: kind === 'container', canTurn: canTurn(kind), onGrid: false }]
  return state.activeSlide ? [] : [{ kind: 'cells', namesStyle: namedStyle.value !== null }]
}

const lists = (): Handler => ({ run: () => {}, notNow: () => t('Cells hold no lists') })
const handlers = computed<Handlers>(() => ({
  ...windowHandlers({
    t,
    open: (name) => frame.value?.openDialog(name),
    leave: (opts) => emit('leave', opts),
    print: openPrint,
    history: { undo: () => session.undo(), redo: () => session.redo(), undoLabel: () => (state.canUndo ? state.undoLabel : ''), redoLabel: () => (state.canRedo ? state.redoLabel : '') },
    paste: () => void pasteFromClipboard(),
    search: () => openSearch(),
    panel: { open: () => frame.value?.isPanelOpen() ?? true, toggle: () => frame.value?.togglePanel() },
    scrapbook: frameScrapbook(() => frame.value),
    replay: { start: () => frame.value?.replayHistory(), notNow: () => (state.entries.length > 0 && state.status === 'open' ? null : t('There is no history to replay yet.')) },
    back: () => session.goBack(),
    theme: { on: dark, toggle: toggleDark },
    ask,
    help: (mode) => frame.value?.openHelp(mode),
    language: { current: () => locale.value, choose },
  }),
  'format.describe': { run: () => openDescribe() },
  'format.apply-named-style': {
    label: () => t('Apply style “{name}”', { name: namedStyle.value?.name ?? '' }),
    run: () => {
      const at = pressed.value
      if (at) void session.applyNamedStyle(at.sheet, at.row, at.col)
    },
  },
  'edit.reference': { run: () => void frame.value?.referenceThing(thingInFocus() ?? '') },
  // references come to sheets with their text boxes
  'edit.go-to-target': { run: () => {}, notNow: () => t('There is no reference here.') },
  ...referenceHandlers(t, null),
  'edit.select-next-object': { run: () => stepObject(1) },
  'edit.select-previous-object': { run: () => stepObject(-1) },
  'edit.rename-sheet': { run: () => askRename(), notNow: () => (shownTab.value ? null : t('Show a sheet first.')) },
  'edit.row-delete': { run: () => void structure('row', false) },
  'edit.column-delete': { run: () => void structure('col', false) },
  'edit.image': { run: () => (dialog.value = 'image') },
  // a text box and a shape go on a slide, as with its tool bar (UX-134)
  'edit.text-box': { run: () => void addSlideText(), notNow: onSlideOnly },
  ...Object.fromEntries(
    ['circle', 'rectangle', 'triangle'].map((id) => [
      `insert.shape.${id}`,
      { run: () => void addSlideShape(id), notNow: () => onSlideOnly() ?? (state.library.some((s) => s.id === id) ? null : t('This server offers no such shape.')) },
    ]),
  ),
  'edit.edit-text': { run: () => grid.value?.editText() },
  'edit.delete': { run: () => void removeObject() },
  ...Object.fromEntries(['latex', 'mermaid', 'typst'].map((type) => [`insert.container.${type}`, { run: () => void addContainer(type) }])),
  'edit.chart': { run: openChartPanel },
  'edit.new-sheet': { run: () => (dialog.value = 'sheet') },
  'edit.row-insert-above': { run: () => void structure('row', true) },
  'edit.row-insert-below': { run: () => void structure('row', true, true) },
  'edit.column-insert-left': { run: () => void structure('col', true) },
  'edit.column-insert-right': { run: () => void structure('col', true, true) },
  // a row or column header's own (its menu runs them on the header pressed)
  'edit.row-height': { run: () => (dialog.value = 'row-size') },
  'edit.column-width': { run: () => (dialog.value = 'col-size') },
  'format.apply-style': { run: () => grid.value?.openStyleMenu(undefined, 'apply'), notNow: styleable },
  'format.look': { run: () => grid.value?.openStyleMenu(), notNow: styleable },
  'format.clear-cell-style': { run: () => void cellHost.clear?.() },
  'format.all-styles': { run: () => (dialog.value = 'styles') },
  'format.rotate-by': { run: () => grid.value?.openRotateBy() },
  ...Object.fromEntries(['bulleted-list', 'numbered-list', 'list-continue', 'list-start', 'list-indent', 'list-outdent', 'number-headings', 'all-numbering'].map((id) => [`format.${id}`, lists()])),
  'format.colours': { run: () => (dialog.value = 'colours') },
  'view.authors': notYet(t), // computes tracks no per-cell authorship yet
  'tools.random': { run: () => openRandom() },
  'tools.resample': { run: () => void resample() },
  'tools.outcomes': { run: () => openOutcomes(cellMenu.value ?? undefined), checked: () => outcomes.value !== null },
  'tools.follow': { run: () => toggleFollow(), checked: () => following.value, label: () => (following.value ? t('Stop Following') : t('Follow Computation')) },
  'tools.names': { run: () => (dialog.value = 'names') },
  'tools.pivot': { run: () => openPivotNew() },
  'tools.sql': { run: () => openSql() },
  // the pivot table's own (its context menu, D1612): on the pivot the cursor is in
  'tools.pivot-value': { run: () => openPivotValue() },
  'tools.pivot-fields': { run: () => togglePivotFields(), checked: () => panelPivot.value !== null },
  'tools.pivot-sql': { run: () => openPivotSql() },
  'tools.pivot-delete': { run: () => openPivotDelete() },
  'edit.change-chart': { run: changeSelectedChart },
  'edit.move-to-slide': { run: () => void moveSelectedToSlide() },
  'edit.move-to-sheet': {
    run: () => void moveSelectedToSheet(),
    notNow: () => (state.sheets.length ? null : t('This workbook has no sheet.')),
  },
  'edit.clear': { run: () => void clearSelection() },
}))

/** Style ▸ Apply… and Edit…: on the cells of a sheet shown, or on an object. */
function styleable(): string | null {
  return objectSelected.value || (state.activeSheet && sheetShown.value) ? null : t('Select cells or an object to style them')
}
async function removeObject() {
  const id = grid.value?.selectedObject()
  if (id) await session.removeObject(id)
}
/** How many objects lie on the sheet or the slide shown. */
const objectsShown = () => (state.activeSlide ? session.slideObjects(state.activeSlide) : session.sheetObjects(state.activeSheet)).length
function changeSelectedChart() {
  const id = state.activeSlide ? state.selected : grid.value?.selectedObject()
  if (id) changeChart(id)
}
async function moveSelectedToSlide() {
  const id = grid.value?.selectedObject()
  if (id) await moveToSlide(id)
}

async function moveSelectedToSheet() {
  if (state.activeSlide && state.selected) await moveToSheet(state.selected)
}

const menus = useMenus('computes', {
  handlers: () => handlers.value,
  facts: () => windowFacts(state, { selection: selectionNow(), objectsHere: objectsShown(), randomNumbers: randomNumbers.value, desktop: frame.value?.inDesktopApp(), previewing: printing.value }),
  notice: (why) => session.notice(why, 'info'),
})
/** A context menu of this window: what fits the thing pressed, by the definition. */
const menuOf: ContextMenuOf = (id, own) => menus.value.context(id, own)

/** A right press on a sheet's or a slide's tab: it is shown, and its menu opens (the definition's `tab`). */
const tabMenu = ref<{ x: number; y: number; id: string } | null>(null)
async function openTabMenu(id: string, kind: 'sheet' | 'slide', at: { x: number; y: number }) {
  await pickTab(id, kind)
  tabMenu.value = { ...at, id }
}
const tabMenuItems = computed(() =>
  tabMenu.value ? menuOf('tab', { 'format.describe': { run: () => void nameDialog.open(tabMenu.value?.id ?? '') }, 'edit.reference': { run: () => void frame.value?.referenceThing(tabMenu.value?.id ?? '') } }) : [],
)

/** The cell's own menu (right press): a pivot table's entries first where the cell is in one (D1612), then the cell's. */
const cellMenuItems = computed(() => {
  const cell = menuOf('cell')
  if (!pivotHere.value) return cell
  const pivot = menuOf('pivot')
  return [...pivot, ...(pivot.length && cell.length ? [{ label: '', separator: true }] : []), ...cell]
})

// Preferences ▸ Shortcuts: the grid's own mouse and keyboard conventions, which are not a single `keydown` chord and so
// were never candidates for the shared map.
const SHORTCUT_NOTES = computed<[string, string][]>(() => [
  [t('Arrows, Tab, Enter'), t('move through the table')],
  [t('F6 / Shift + F6'), t('leave the table: on to the next / back to the previous part of the window')],
  [t('Shift + arrows or drag'), t('select a block')],
  [t('Ctrl + arrows'), t('jump to the edge of a block of data')],
  [t('Type, F2 or double click'), t('edit a cell (others are kept out of it while you do)')],
  [t('Enter / Tab / Esc'), t('keep and go down / keep and go right / cancel')],
  [t('Ctrl + C / X / V'), t('copy, cut and paste, also from and to other programs')],
])
</script>

<template>
  <DocumentFrame
    ref="frame"
    app="computes"
    :session="session"
    :menus="menus"
    :export-formats="EXPORT_FORMATS"
    :shortcut-notes="SHORTCUT_NOTES"
    :extra-shortcuts="extraShortcuts"
    :scrapbook-host="scrapbookHost"
    @leave="(opts) => emit('leave', opts)"
    @edit-style="editStyle"
    @saved="grid?.focus()"
  >
    <template #toolbar>
      <InsertBar
        v-if="!printing && state.activeSlide"
        data-region="toolbar"
        :shapes="state.library"
        :can-delete="state.selected !== null"
        :can-undo="state.canUndo"
        :can-redo="state.canRedo"
        :undo-label="state.undoLabel"
        :redo-label="state.redoLabel"
        :readonly="readonly"
        @text="addSlideText"
        @shape="addSlideShape"
        @image="dialog = 'image'"
        @remove="removeFromSlide"
        @undo="session.undo()"
        @redo="session.redo()"
      />
      <div v-else-if="!printing" class="formulaRow" data-region="toolbar">
        <FormulaBar
          :label="label"
          :text="formulaText"
          :editing="edit !== null"
          :can-undo="state.canUndo"
          :can-redo="state.canRedo"
          :undo-label="state.undoLabel"
          :redo-label="state.redoLabel"
          :readonly="readonly"
          :names="sheetNames"
          @goto="goto"
          @goto-name="selectName"
          @manage-names="dialog = 'names'"
          @focus-text="beginEdit()"
          @update:text="updateText"
          @caret="moveCaret"
          @commit="commit('down')"
          @cancel="cancel"
          @undo="session.undo()"
          @redo="session.redo()"
        >
          <StylePicker v-if="state.activeSheet && sheetShown" :host="activeHost" :hint="hintOf('format.look')" @look="grid?.openStyleMenu()" @styled="grid?.focus()" />
          <button
            v-if="state.activeSheet && sheetShown"
            type="button"
            class="draw"
            :disabled="readonly"
            :title="t('Draw new random numbers ({key})', { key: hintOf('tools.resample') ?? '' })"
            :aria-label="t('Draw {n}: draw new random numbers', { n: state.random?.draw ?? 1 })"
            @click="resample()"
          >
            {{ t('Draw {n}', { n: state.random?.draw ?? 1 }) }}
          </button>
        </FormulaBar>
        <FollowPill v-if="following && state.trace" class="followPill" :trace="state.trace" @reach="setReach" @stop="stopFollowing" />
        <ul v-if="completing" class="completion" :class="{ below: formulaHelp }" role="listbox" :aria-label="t('completions')" data-testid="completion">
          <li
            v-for="(item, i) in completing.items"
            :key="item.label"
            role="option"
            :aria-selected="i === choice"
            :class="{ on: i === choice }"
            @mousedown.prevent="takeCompletion(item)"
          >
            <span class="mono">{{ item.label }}</span><small>{{ item.detail }}</small>
          </li>
        </ul>
        <div role="status">
          <div v-if="formulaHelp" class="formulaHelp">
            <span class="sig mono">{{ formulaHelp.signature }}</span>
            <span v-if="formulaExample" class="example mono">{{ formulaExample }}</span>
          </div>
        </div>
      </div>
    </template>
    <PrintPreview v-if="printing" ref="preview" :source="printSource" @close="closePrint" />
    <div v-else-if="state.activeSlide" class="stage">
      <SlideCanvas ref="canvas" class="canvas" data-region="document" :menu-of="menuOf" :session="session" :show-grid="false" :marks="slideMarks" @styles="dialog = 'styles'" @move-to-sheet="moveToSheet" @change-chart="changeChart" />
    </div>
    <SheetGrid
      v-else-if="state.activeSheet"
      ref="grid"
      data-region="document"
      :menu-of="menuOf"
      :session="session"
      :sheet="state.activeSheet"
      :sel="sel"
      :edit="edit"
      :pointing="pointing"
      :anchored="pointed"
      :cell-host="cellHost"
      :marks="searchMarks"
      @pointerdown.capture="session.clearBack()"
      @object="objectSelected = $event"
      @describe="openDescribe"
      @move-to-slide="moveToSlide"
      @change-chart="changeChart"
      @styles="dialog = 'styles'"
      @select="select"
      @move="moveBy"
      @type="beginEdit($event)"
      @begin-edit="beginEdit()"
      @update:edit-text="updateText"
      @caret="moveCaret"
      @commit="commit($event)"
      @cancel="cancel"
      @clear="clearSelection"
      @paste="paste"
      @select-all="sel = { row: 0, col: 0, row2: VIEW_ROWS - 1, col2: VIEW_COLS - 1 }"
      @header-menu="openHeaderMenu"
      @table-menu="openTableMenu"
      @cell-menu="(x, y, row, col) => ((cellMenu = { x, y }), (pressed = { sheet: state.activeSheet, row, col }))"
      @view="seen"
    />
    <div v-else class="nosheet">{{ t('This document has no sheet yet.') }}</div>
    <div class="sr-only" role="status" aria-live="polite" aria-atomic="true">{{ announcement }}</div>
    <template #footer>
      <FooterBar v-if="!printing" data-region="footer" :state="state" :summary="summary" :object-place="objectPlace" :can-add="!readonly" :marks="marks" @pick="pickTab" @add="dialog = 'sheet'" @rename="askRename" @menu="openTabMenu" />
    </template>
    <template #overlay>
      <SearchPanel
        v-if="searchOpen"
        ref="searchPanel"
        :host="searchHost"
        :replace="searchReplace"
        @close="closeSearch"
        @view="searchView = $event"
        @help="frame?.openHelp('how-to', searchHost.helpTopic)"
      />
      <ChartPanel
        v-if="chartOpen"
        :key="chartChanged?.object ?? ''"
        ref="chartPanel"
        :change="chartChanged"
        :session="session"
        :sheet="state.activeSheet"
        :slide="state.activeSlide"
        :range="b"
        :readonly="readonly"
        :beside="searchOpen"
        :anchor-for="anchorForChart"
        @close="closeChartPanel"
        @inserted="chartInserted"
        @updated="closeChartPanel"
      />
      <RandomDialog
        v-if="dialog === 'random'"
        :session="session"
        :target="label"
        :readonly="readonly"
        @close="dialog = null"
        @insert="insertRandom"
      />
      <OutcomePopover v-if="outcomes" :session="session" :sheet="state.activeSheet" :row="outcomes.row" :col="outcomes.col" :x="outcomes.x" :y="outcomes.y" @close="outcomes = null" />
      <ContextMenu v-if="tabMenu" :x="tabMenu.x" :y="tabMenu.y" :items="tabMenuItems" :label="t('Tab menu')" @close="tabMenu = null" />
      <ContextMenu v-if="cellMenu" :x="cellMenu.x" :y="cellMenu.y" :items="cellMenuItems" :width="290" :label="t('Cell menu')" @close="cellMenu = null" />
      <PromptDialog v-if="dialog === 'rename' && renaming" :title="t('Rename sheet')" :label="t('Name')" :ok="t('Rename')" required :initial="renaming.name" @ok="rename" @close="dialog = null" />
      <PromptDialog v-if="dialog === 'sheet'" :title="t('New sheet')" :label="t('Name')" :ok="t('Add Sheet')" required :initial="session.freeSheetName()" :placeholder="t('Forecast')" @ok="addSheet" @close="dialog = null" />
      <NameAndDescribeDialog v-if="nameDialog.details.value" :details="nameDialog.details.value" @save="nameDialog.save" @close="nameDialog.close" />
      <ImageImportDialog v-if="dialog === 'image'" :add="addPicture" @close="dialog = null" @inserted="imageInserted" />
      <NamesDialog
        v-if="dialog === 'names'"
        :session="session"
        :readonly="readonly"
        :scope-name="scopeName"
        @close="dialog = null"
        @goto="selectName"
        @edit-query="(n) => n.anchor && openSql({ row: n.anchor.row, col: n.anchor.col })"
      />
      <PivotCreateDialog
        v-if="dialog === 'pivot-new'"
        :session="session"
        :sheet-name="sheetName(state.activeSheet)"
        :cursor="{ row: sel.row, col: sel.col }"
        @close="dialog = null"
        @created="pivotCreated"
      />
      <PivotPanel
        v-if="panelPivot"
        :session="session"
        :pivot="panelPivot"
        :readonly="readonly"
        @close="((pivotPanelName = null), grid?.focus())"
        @value-settings="(index) => (pivotValue = { name: panelPivot!.name, index })"
        @members="(field) => (pivotMembersOf = { name: panelPivot!.name, field })"
        @sql="pivotSqlName = panelPivot!.name"
      />
      <PivotValueDialog v-if="pivotValue && state.pivots.some((p) => p.name === pivotValue!.name)" :session="session" :pivot="state.pivots.find((p) => p.name === pivotValue!.name)!" :index="pivotValue.index" @close="pivotValue = null" />
      <PivotMembersDialog
        v-if="pivotMembersOf && state.pivots.some((p) => p.name === pivotMembersOf!.name)"
        :session="session"
        :pivot="state.pivots.find((p) => p.name === pivotMembersOf!.name)!"
        :field="pivotMembersOf.field"
        :sheet="state.activeSheet"
        :readonly="readonly"
        @close="pivotMembersOf = null"
      />
      <PivotSqlDialog v-if="pivotSqlName" :session="session" :name="pivotSqlName" :readonly="readonly" @close="pivotSqlName = null" />
      <PivotDeleteDialog v-if="pivotDeleteName" :session="session" :name="pivotDeleteName" @close="((pivotDeleteName = null), grid?.focus())" />
      <NameDefinePopover
        v-if="defining"
        :x="defining.x"
        :y="defining.y"
        :name="defining.name"
        :existing="defining.existing"
        :region="defining.region"
        :refers-to="defining.refersTo"
        :sheet-name="sheetName(state.activeSheet)"
        :sheet="state.activeSheet"
        :header-guess="defining.headerGuess"
        :taken="(name, scope) => state.names.some((n) => n.scope === scope && n.name.toLowerCase() === name.toLowerCase())"
        @define="define"
        @close="((defining = null), grid?.focus())"
      />
      <TableMenu v-if="tableMenu" :table="tableMenu.table" :offset="tableMenu.offset" :x="tableMenu.x" :y="tableMenu.y" :readonly="readonly" @pick="pickPurpose" @close="tableMenu = null" />
      <SqlEditor
        v-if="sqlEditor"
        :session="session"
        :sheet="state.activeSheet"
        :row="sqlEditor.row"
        :col="sqlEditor.col"
        :x="sqlEditor.x"
        :y="sqlEditor.y"
        :query="sqlEditor.query"
        :result-name="sqlEditor.resultName"
        :readonly="readonly"
        @close="((sqlEditor = null), grid?.focus())"
        @applied="((sqlEditor = null), grid?.focus())"
      />
      <ResultNote
        v-if="note && noteView"
        :x="note.x"
        :y="note.y"
        :note="noteView"
        :readonly="readonly"
        @close="note = null"
        @edit-query="openSql({ row: note.row, col: note.col })"
        @copy-values="noteCopyValues"
        @select-blocker="noteSelectBlocker"
        @use-word="noteUseWord"
      />
      <StylesDialog v-if="dialog === 'styles'" :host="cellHost" :edit-first="styleToEdit" @close="(dialog = null), (styleToEdit = undefined)" />
      <PaletteDialog v-if="dialog === 'colours'" :host="styleHost" :builtin="state.palette?.builtin ?? []" @close="dialog = null" @reset="resetPalette" />
      <LineSizeDialog
        v-if="dialog === 'row-size' || dialog === 'col-size'"
        :session="session"
        :sheet="state.activeSheet"
        :axis="dialog === 'row-size' ? 'row' : 'col'"
        :first="dialog === 'row-size' ? b.r0 : b.c0"
        :last="dialog === 'row-size' ? b.r1 : b.c1"
        @close="dialog = null"
      />
      <ContextMenu
        v-if="headerMenu"
        :x="headerMenu.x"
        :y="headerMenu.y"
        :items="menuOf(headerMenu.axis === 'row' ? 'row-header' : 'column-header')"
        :label="headerMenu.axis === 'row' ? t('Row menu') : t('Column menu')"
        @close="headerMenu = null"
      />
    </template>
  </DocumentFrame>
</template>

<style scoped>
.formulaRow {
  position: relative;
}
/* "Draw N" (E6.22): fresh random numbers for everybody, in the formula row where the person is working on cells. */
.draw {
  flex: none;
  border: 1px solid var(--line-field);
  border-radius: 999px;
  background: var(--surface);
  color: var(--text);
  padding: 3px 12px;
  font-size: 12.5px;
  font-variant-numeric: tabular-nums;
  cursor: pointer;
}
.draw:disabled {
  opacity: 0.5;
  cursor: default;
}
/* The strip of a followed computation floats at the top right of the grid, over the corner of the column letters. */
.followPill {
  position: absolute;
  z-index: 5;
  top: calc(100% + 6px);
  right: 16px;
}
.completion {
  position: absolute;
  z-index: 6;
  top: 100%;
  left: 118px;
  margin: 2px 0 0;
  padding: 4px;
  min-width: 240px;
  list-style: none;
  background: var(--surface);
  border: 1px solid var(--line-field);
  border-radius: var(--radius-floating);
  box-shadow: 0 8px 24px rgb(31 26 51 / 16%);
}
.completion.below {
  top: calc(100% + 30px);
}
.completion li {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  padding: 4px 8px;
  border-radius: 6px;
  font-size: 12.5px;
  cursor: pointer;
}
.completion li small {
  color: var(--muted);
}
.completion li.on {
  background: var(--mist);
  color: var(--ink);
}
.completion li.on small {
  color: var(--ink);
}
.formulaHelp {
  position: absolute;
  z-index: 5;
  top: 100%;
  left: 118px; /* roughly where the formula text starts, past the cell-name box and undo/redo (FormulaBar.vue) */
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: calc(100% - 140px);
  padding: 5px 10px;
  border-radius: 0 0 8px 8px;
  background: var(--ink);
  color: #e6e0f5;
  font-size: 11.5px;
  box-shadow: 0 4px 10px rgb(0 0 0 / 18%);
  /* It sits over the column letters exactly while a formula is being typed — the moment a person clicks a letter
     to pick a whole column (e2e/pointing.cjs). It only reads, so clicks go through it to the header beneath. */
  pointer-events: none;
}
.formulaHelp .sig {
  color: #fff;
  flex: 0 0 auto;
}
.formulaHelp .example {
  color: rgb(230 224 245 / 65%);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.nosheet {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.stage {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}
.canvas {
  flex: 1;
}
</style>
