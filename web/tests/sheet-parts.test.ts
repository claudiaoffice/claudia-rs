// The parts of the sheet workspace that left SheetWorkspace.vue (E11.9): the formula bar's list and help, defining a
// name, the query notes, the pivot tables and the charts. Each runs over a fake session and grid here.
import { describe, expect, it, vi } from 'vitest'
import { nextTick, reactive, ref } from 'vue'
import type { Content } from '~/lib/cells'
import { useFormulaCompletion, useFormulaHelp } from '~/lib/formula-bar'
import { useNameDefining } from '~/lib/name-defining'
import type { NameInfo } from '~/lib/names'
import { useQueryNotes } from '~/lib/query-notes'
import { single, type Sel } from '~/lib/selection'
import type { Session } from '~/lib/session'
import { useSheetCharts } from '~/lib/sheet-charts'
import type { EditState, SheetContext } from '~/lib/sheet-context'
import { useSheetPivots } from '~/lib/sheet-pivots'

const t = (msgid: string) => msgid
const flush = () => new Promise((resolve) => setTimeout(resolve, 0))

function name(over: Partial<NameInfo>): NameInfo {
  return { id: 'n', name: 'Sales', scope: null, kind: 'range', header: true, grows: false, purpose: 'none', column_purposes: [], sheet: 's1', sheet_name: 'Data', region: { sheet: 's1', row0: 0, col0: 0, row1: 1, col1: 1 }, a1: null, anchor: null, columns: [], rows: 0, ...over } as NameInfo
}

function sheet(cells: Record<string, Content> = {}, over: Record<string, unknown> = {}) {
  const state = reactive({
    activeSheet: 's1',
    activeSlide: '',
    sheets: [{ id: 's1', name: 'Data' }],
    names: [] as NameInfo[],
    pivots: [] as unknown[],
    objects: {} as Record<string, { ref?: string }>,
    ...over,
  })
  const session = {
    state,
    cell: vi.fn((_s: string, r: number, c: number) => cells[`${r},${c}`] ?? null),
    tellLookOnly: vi.fn(),
    notice: vi.fn(),
    defineName: vi.fn(async () => true),
    defineSql: vi.fn(async () => true),
    functionHelp: vi.fn(async () => false as const),
    select: vi.fn(async () => true),
    moveToSlide: vi.fn(async () => 'slide-2' as string | null),
    moveToSheet: vi.fn(async () => 's1' as string | null),
  }
  const grid = { focus: vi.fn(), selectObject: vi.fn(), showObject: vi.fn(), anchorPoint: vi.fn(() => ({ x: 10, y: 20 }) as { x: number; y: number } | null) }
  const look = ref(false)
  const c: SheetContext = {
    t,
    session: session as unknown as Session,
    sel: ref<Sel>(single(0, 0)),
    edit: ref<EditState | null>(null),
    readonly: () => look.value,
    grid: () => grid,
  }
  return { c, session, grid, state, look }
}

function key(name: string, shiftKey = false) {
  return { key: name, shiftKey, preventDefault: vi.fn(), stopPropagation: vi.fn() } as unknown as KeyboardEvent
}

describe('the formula bar’s list of names', () => {
  const names = () => [name({ name: 'Sales' }), name({ id: 'm', name: 'Salaries' })]

  it('lists the names that fit what is typed, moves the mark with the arrows and takes it with Tab', async () => {
    const edit = ref<EditState | null>({ sheet: 's1', row: 0, col: 0, text: '=Sal', caret: 4 })
    const taken = vi.fn()
    const list = useFormulaCompletion(edit, names, taken)
    expect(list.completing.value?.items.map((i) => i.label)).toEqual(['Salaries', 'Sales'])
    list.onKey(key('ArrowDown'))
    expect(list.choice.value).toBe(1)
    list.onKey(key('ArrowUp'))
    list.onKey(key('ArrowUp'))
    expect(list.choice.value).toBe(1)
    const tab = key('Tab')
    list.onKey(tab)
    expect(edit.value!.text).toBe('=Sales')
    expect(taken).toHaveBeenCalledWith(6)
    expect(tab.preventDefault).toHaveBeenCalled()
    await nextTick()
  })

  it('closes with Escape until something else is typed, and leaves other keys alone', async () => {
    const edit = ref<EditState | null>({ sheet: 's1', row: 0, col: 0, text: '=Sal', caret: 4 })
    const list = useFormulaCompletion(edit, names, vi.fn())
    const enter = key('Enter')
    list.onKey(enter)
    expect(enter.preventDefault).not.toHaveBeenCalled()
    list.onKey(key('Escape'))
    await nextTick()
    expect(list.completing.value).toBeNull()
    list.onKey(key('Tab'))
    expect(edit.value!.text).toBe('=Sal')
    edit.value = { ...edit.value!, text: '=1+Sa', caret: 5 }
    await nextTick()
    expect(list.completing.value).not.toBeNull()
  })

  it('has nothing to offer outside a formula or outside an edit', () => {
    const edit = ref<EditState | null>(null)
    const list = useFormulaCompletion(edit, names, vi.fn())
    expect(list.completing.value).toBeNull()
    list.take()
    edit.value = { sheet: 's1', row: 0, col: 0, text: 'Sal', caret: 3 }
    expect(list.completing.value).toBeNull()
  })
})

describe('the formula bar’s help', () => {
  it('asks for the help of the function the caret is in, and drops an answer that comes too late', async () => {
    const edit = ref<EditState | null>(null)
    const session = { functionHelp: vi.fn(async (n: string) => (n === 'XLOOKUP' ? { signature: 'XLOOKUP(…)', help: 'Looks up.\n\nXLOOKUP(1, A:A, B:B)\nmore' } : false as const)) }
    const help = useFormulaHelp(edit, session)
    edit.value = { sheet: 's1', row: 0, col: 0, text: '=XLOOKUP(', caret: 9 }
    await nextTick()
    await flush()
    expect(help.help.value?.signature).toBe('XLOOKUP(…)')
    expect(help.example.value).toBe('XLOOKUP(1, A:A, B:B)')
    edit.value = { sheet: 's1', row: 0, col: 0, text: '=NOPE(', caret: 6 }
    await nextTick()
    await flush()
    expect(help.help.value).toBeNull()
    edit.value = null
    await nextTick()
    expect(help.example.value).toBe('')
  })
})

describe('defining a name', () => {
  it('opens under the name box for the selection, guessing a header from the first row', () => {
    const { c } = sheet({ '0,0': { t: 'text', v: 'Region' }, '0,1': { t: 'text', v: 'Sum' }, '1,0': { t: 'text', v: 'North' }, '1,1': { t: 'int', v: 3 } })
    c.sel.value = { row: 0, col: 0, row2: 4, col2: 1 }
    const names = useNameDefining(c, () => ({ left: 30, bottom: 50 }))
    names.open({ kind: 'define', name: 'Sales' } as never)
    expect(names.defining.value).toMatchObject({ x: 30, y: 56, name: 'Sales', existing: null, refersTo: 'Data!A1:B5', headerGuess: true })
  })

  it('redefines a name, places itself without a name box, and tells a viewer why not', () => {
    const { c, session, look } = sheet()
    const names = useNameDefining(c, () => null)
    const existing = name({ name: 'Old' })
    names.open({ kind: 'redefine', name: existing } as never)
    expect(names.defining.value).toMatchObject({ x: 12, y: 86, name: 'Old', existing, headerGuess: false })
    look.value = true
    names.open({ kind: 'define', name: 'X' } as never)
    expect(session.tellLookOnly).toHaveBeenCalled()
  })

  it('defines it and gives the grid the keyboard; keeps the dialog when the server refuses', async () => {
    const { c, session, grid } = sheet()
    const names = useNameDefining(c, () => null)
    names.open({ kind: 'define', name: 'X' } as never)
    session.defineName.mockResolvedValueOnce(false)
    await names.define({ name: 'X', scope: null })
    expect(names.defining.value).not.toBeNull()
    await names.define({ name: 'X', scope: null })
    expect(names.defining.value).toBeNull()
    expect(grid.focus).toHaveBeenCalled()
  })

  it('sets the purpose of a table’s row or column from its menu', async () => {
    const { c, session } = sheet()
    const names = useNameDefining(c, () => null)
    await names.pickPurpose(null, 'facts' as never)
    expect(session.defineName).not.toHaveBeenCalled()
    names.openTableMenu(name({ name: 'T' }), 1, 5, 6)
    expect(names.tableMenu.value).toMatchObject({ offset: 1, x: 5, y: 6 })
    await names.pickPurpose(1, 'facts' as never)
    expect(names.tableMenu.value).toBeNull()
    expect(session.defineName).toHaveBeenCalled()
  })

  it('names a scope after its sheet, or the workbook', () => {
    const names = useNameDefining(sheet().c, () => null)
    expect([names.scopeName(null), names.scopeName('s1'), names.scopeName('gone')]).toEqual(['Workbook', 'Data', 'Sheet'])
  })
})

describe('the query notes and the SQL editor', () => {
  const query = '=SQL("select * from Sales")'
  const owner = name({ name: 'Result', anchor: { sheet: 's1', row: 0, col: 0 }, region: { sheet: 's1', row0: 0, col0: 0, row1: 1, col1: 1 } })
  const cells = (): Record<string, Content> => ({
    '0,0': { t: 'text', v: 'a', f: query },
    '0,1': { t: 'int', v: 1, spill: true, from: [0, 0] },
    '1,0': { t: 'text', v: 'b', spill: true, from: [0, 0] },
    '1,1': { t: 'int', v: 2, spill: true, from: [0, 0] },
    '3,0': { t: 'error', v: '#SPILL!', d: 'the result needs B5, but B5 holds a value' },
    '4,0': { t: 'error', v: '#SQL!', d: 'no such column: Regoin', f: '=SQL("select Regoin from Sales")' },
  })

  it('opens the SQL editor on the query a spilled cell comes from, with its result’s name', () => {
    const { c, state } = sheet(cells())
    state.names = [owner]
    const notes = useQueryNotes(c, vi.fn())
    notes.openSql({ row: 1, col: 1 })
    expect(notes.sqlEditor.value).toEqual({ row: 0, col: 0, x: 10, y: 20, query: 'select * from Sales', resultName: 'Result' })
  })

  it('opens it on the active cell, empty, and tells a viewer why not', () => {
    const { c, session, grid, look } = sheet()
    grid.anchorPoint.mockReturnValue(null)
    const notes = useQueryNotes(c, vi.fn())
    notes.openSql()
    expect(notes.sqlEditor.value).toEqual({ row: 0, col: 0, x: 120, y: 140, query: '', resultName: '' })
    look.value = true
    notes.openSql()
    expect(session.tellLookOnly).toHaveBeenCalled()
  })

  it('says where a spilled cell comes from, follows the selection, and is quiet while typing', async () => {
    const { c } = sheet(cells())
    const notes = useQueryNotes(c, vi.fn())
    c.sel.value = single(1, 1)
    await nextTick()
    expect(notes.view.value).toEqual({ kind: 'spill', from: 'A1' })
    c.sel.value = single(0, 0)
    await nextTick()
    expect(notes.view.value).toBeNull()
    c.edit.value = { sheet: 's1', row: 1, col: 1, text: '', caret: 0 }
    notes.noteFor(1, 1)
    expect(notes.note.value).toBeNull()
  })

  it('names what blocks a result and selects it', () => {
    const { c, grid } = sheet(cells())
    const notes = useQueryNotes(c, vi.fn())
    notes.noteFor(3, 0)
    expect(notes.view.value).toMatchObject({ kind: 'blocked', blocker: 'B5' })
    notes.selectBlocker()
    expect([c.sel.value.row, c.sel.value.col]).toEqual([4, 1])
    expect(grid.focus).toHaveBeenCalled()
  })

  it('offers the column the query may have meant and puts it in', async () => {
    const { c, state, session } = sheet(cells())
    state.names = [name({ name: 'Sales', columns: [{ name: 'Region' }] as never })]
    const notes = useQueryNotes(c, vi.fn())
    notes.noteFor(4, 0)
    expect(notes.view.value).toMatchObject({ kind: 'sql', mend: { wrong: 'Regoin', right: 'Region' } })
    await notes.useWord()
    expect(session.defineSql).toHaveBeenCalledWith('s1', 4, 0, 'select Region from Sales', null)
  })

  it('copies a whole result as tab-separated values, and says when it cannot', async () => {
    const { c, state, session, grid } = sheet(cells())
    state.names = [owner]
    const copy = vi.fn(async () => {})
    const notes = useQueryNotes(c, copy)
    notes.noteFor(1, 1)
    await notes.copyValues()
    expect(copy).toHaveBeenCalledWith('a\t1\nb\t2')
    expect(session.notice).toHaveBeenLastCalledWith('Copied the result as values.', 'info')
    notes.noteFor(1, 1)
    copy.mockRejectedValueOnce(new Error('no'))
    await notes.copyValues()
    expect(session.notice).toHaveBeenLastCalledWith('The browser did not allow copying.', 'warning')
    state.names = []
    notes.noteFor(1, 1)
    await notes.copyValues()
    expect(session.notice).toHaveBeenLastCalledWith('This result has no name to take its cells from: select them and copy (Ctrl+C).', 'info')
    grid.anchorPoint.mockReturnValue(null)
    notes.noteFor(1, 1)
    expect(notes.note.value).toBeNull()
  })
})

describe('the pivot tables', () => {
  const labels = { sum_of: 'Sum of {field}', count_of: 'Count of {field}', average_of: 'Average of {field}', min_of: 'Min of {field}', max_of: 'Max of {field}' }
  const pivot = (values: unknown[] = [{ field: 'Amount', aggregation: 'sum' }, { field: 'Units', aggregation: 'sum' }]) => ({
    name: 'P1',
    definition: { values },
    labels,
    region: { sheet: 's1', row0: 0, col0: 0, row1: 5, col1: 3 },
    header_rows: 1,
  })
  function pivots(over: Record<string, unknown> = {}) {
    const s = sheet({ '0,2': { t: 'text', v: 'Sum of Units' } }, { pivots: [pivot()] })
    const host = { ...s.c, sheetShown: () => s.state.activeSlide === '', openNew: vi.fn(), showSheet: vi.fn(async () => {}), ...over }
    return { ...s, host, p: useSheetPivots(host) }
  }

  it('knows the pivot table the cursor is in, only while a sheet is shown', () => {
    const { p, c, state } = pivots()
    expect(p.here.value?.name).toBe('P1')
    c.sel.value = single(9, 9)
    expect(p.here.value).toBeNull()
    c.sel.value = single(1, 1)
    state.activeSlide = 'slide-1'
    expect(p.here.value).toBeNull()
  })

  it('shows and hides the field panel; says where the cursor must be', () => {
    const { p, c, session, grid } = pivots()
    p.toggleFields()
    expect(p.panel.value?.name).toBe('P1')
    p.toggleFields()
    expect(p.panelName.value).toBeNull()
    expect(grid.focus).toHaveBeenCalled()
    c.sel.value = single(9, 9)
    p.toggleFields()
    expect(session.notice).toHaveBeenCalledWith('Put the cursor in a pivot table first.', 'warning')
  })

  it('lets the panel go when its pivot table is deleted', async () => {
    const { p, state } = pivots()
    p.toggleFields()
    await flush()
    state.pivots = []
    await flush()
    expect(p.panelName.value).toBeNull()
  })

  it('opens the value field of the cursor’s column, or the one asked for', () => {
    const { p, c } = pivots()
    c.sel.value = single(1, 2)
    p.openValue()
    expect(p.value.value).toEqual({ name: 'P1', index: 1 })
    p.openValue(0)
    expect(p.value.value).toEqual({ name: 'P1', index: 0 })
  })

  it('says when there is no value field yet, and opens nothing for a viewer', () => {
    const s = pivots()
    s.state.pivots = [pivot([])]
    s.p.openValue()
    expect(s.session.notice).toHaveBeenCalledWith('This pivot table has no value field yet. Put a field into Values.', 'warning')
    s.look.value = true
    s.p.openValue(0)
    s.p.openDelete()
    expect([s.p.value.value, s.p.deleting.value]).toEqual([null, null])
  })

  it('opens its SQL and its deletion; a new one for an editor only', () => {
    const { p, host, session, look } = pivots()
    p.openSql()
    p.openDelete()
    expect([p.sqlOf.value, p.deleting.value]).toEqual(['P1', 'P1'])
    p.openNew()
    expect(host.openNew).toHaveBeenCalled()
    look.value = true
    p.openNew()
    expect(session.tellLookOnly).toHaveBeenCalled()
  })

  it('shows a new pivot table’s sheet with its field panel', async () => {
    const { p, host, state } = pivots()
    state.pivots = [pivot(), { ...pivot(), name: 'P2' }]
    await p.created('P1', 's1')
    expect(host.showSheet).not.toHaveBeenCalled()
    await p.created('P2', 's2')
    expect(host.showSheet).toHaveBeenCalledWith('s2')
    expect(p.panelName.value).toBe('P2')
  })
})

describe('the charts', () => {
  function charts() {
    const s = sheet({}, { objects: { o1: { ref: 'c1' }, o2: {} } })
    const panel = { isChanged: vi.fn(() => false), focus: vi.fn(), stay: vi.fn() }
    const host = { ...s.c, panel: () => panel, refocus: vi.fn(), focusSlide: vi.fn(), showTab: vi.fn(async () => {}), drawn: vi.fn(async () => {}) }
    return { ...s, panel, host, ch: useSheetCharts(host) }
  }

  it('puts a new chart at the selection’s top-left cell', () => {
    const { ch, c } = charts()
    c.sel.value = { row: 4, col: 2, row2: 2, col2: 3 }
    expect(ch.anchor()).toEqual({ row: 2, col: 2, w: 480, h: 300 })
  })

  it('opens the panel for a new chart or one to change; a chart without a definition opens none', () => {
    const { ch } = charts()
    ch.change('o2')
    expect(ch.open.value).toBe(false)
    ch.change('o1')
    expect([ch.open.value, ch.changed.value]).toEqual([true, { object: 'o1', chart: 'c1' }])
  })

  it('keeps one panel: the same chart takes the focus, a changed panel stays, an unchanged one gives way', () => {
    const { ch, panel } = charts()
    ch.openNew()
    ch.openNew()
    expect(panel.focus).toHaveBeenCalled()
    panel.isChanged.mockReturnValueOnce(true)
    ch.change('o1')
    expect(panel.stay).toHaveBeenCalled()
    expect(ch.changed.value).toBeNull()
    ch.change('o1')
    expect(ch.changed.value).toEqual({ object: 'o1', chart: 'c1' })
  })

  it('closes the panel and gives the keyboard back', () => {
    const { ch, host } = charts()
    ch.openNew()
    ch.close()
    expect(ch.open.value).toBe(false)
    expect(host.refocus).toHaveBeenCalled()
  })

  it('shows a new chart where it was made: its own slide, the slide shown, or the sheet', async () => {
    const { ch, host, session, grid } = charts()
    await ch.inserted({ object: 'o1', slide: 'sl' }, 'slide')
    expect(host.showTab).toHaveBeenCalledWith('sl', 'slide')
    await ch.inserted({ object: 'o1', slide: null }, 'on_slide')
    expect(session.select).toHaveBeenCalledWith('o1')
    expect(host.focusSlide).toHaveBeenCalled()
    await ch.inserted({ object: 'o1', slide: null }, 'on_sheet' as never)
    expect(grid.selectObject).toHaveBeenCalledWith('o1')
  })

  it('moves a chart onto a slide of its own and back onto a sheet, in view', async () => {
    const { ch, host, session, grid } = charts()
    await ch.moveToSlide('o1')
    expect(host.showTab).toHaveBeenCalledWith('slide-2', 'slide')
    await ch.moveToSheet('o1')
    expect(session.select).toHaveBeenCalledWith(null)
    expect(host.showTab).toHaveBeenLastCalledWith('s1', 'sheet')
    expect(grid.showObject).toHaveBeenCalledWith('o1')
    session.moveToSlide.mockResolvedValueOnce(null)
    session.moveToSheet.mockResolvedValueOnce(null)
    host.showTab.mockClear()
    await ch.moveToSlide('o1')
    await ch.moveToSheet('o1')
    expect(host.showTab).not.toHaveBeenCalled()
  })
})
