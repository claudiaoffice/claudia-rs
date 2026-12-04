// The chart panel's draft, its source and the preview that follows it (E6.33, D1863, D1865).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { byPurpose, chartPreview, draftFrom, draftOf, fitToKind, formOf, PREVIEW_DELAY, sameDraft, shapeOf, sourceGone, type PanelForm, type PreviewShown } from '~/lib/chart-panel'
import type { ChartDraft, ChartKind, ChartReading, ChartSpec } from '~/lib/charts'
import type { NameInfo } from '~/lib/names'

const FIGURE = { data: [], layout: {} }
const READING: ChartReading = { columns: [], channels: {}, left_out: [], axis_titles: {}, options: {}, problems: [] }
const kind = (extra: Partial<ChartKind> = {}): ChartKind => ({
  id: 'bar',
  purpose: 'Compare categories',
  name: 'Bar',
  channels: [
    { id: 'category', name: 'Category', required: true, many: false, accepts: ['category'], same_as: '' },
    { id: 'value', name: 'Value', required: true, many: true, accepts: ['number'], same_as: '' },
  ],
  options: [{ id: 'gridlines', name: 'Gridlines', default: true }],
  axes: [
    { id: 'x', name: 'X axis' },
    { id: 'y', name: 'Y axis' },
  ],
  sample: FIGURE,
  ...extra,
})
const form = (extra: Partial<PanelForm> = {}): PanelForm => ({
  source: { kind: 'cells', sheet: 's1', r0: 3, c0: 1, r1: 0, c1: 0 },
  chartKind: 'bar',
  seriesIn: 'columns',
  headerRow: false,
  title: ' Sales ',
  legend: true,
  channels: {},
  options: {},
  axisTitles: { x: ' Region ' },
  untitled: {},
  ...extra,
})
const NAME = { id: 'r1', name: 'Sales', scope: null, region: { sheet: 's1', row0: 0, col0: 0, row1: 3, col1: 1 } } as NameInfo

describe('the draft a form says', () => {
  it('names the cells, trims what was typed, and has every option and axis of the kind', () => {
    const draft = draftOf(form(), kind())!
    expect(draft).toMatchObject({ title: 'Sales', legend: true })
    const [one] = draft.subplots
    expect(one).toMatchObject({ kind: 'bar', options: { gridlines: true }, axis_titles: { x: 'Region', y: null } })
    expect(one!.source).toMatchObject({ header_row: false, series_in: 'columns', range: { first: { row: 0, col: 0, sheet: 's1' }, last: { row: 3, col: 1 } } })
  })

  it('gives a name its header row, whatever the tick says, and points to it by its id', () => {
    const draft = draftOf(form({ source: { kind: 'name', id: 'r1', name: 'Sales' } }), kind())!
    expect(draft.subplots[0]!.source).toEqual({ named: 'r1', series_in: 'columns', header_row: true })
  })

  it('has an axis title that is typed, automatic when nothing is, or none', () => {
    const said = form({ axisTitles: { x: '  ', y: 'Euro' }, untitled: { y: true } })
    expect(draftOf(said, kind())!.subplots[0]!.axis_titles).toEqual({ x: null, y: '' })
    expect(draftOf({ ...said, untitled: {} }, kind())!.subplots[0]!.axis_titles).toEqual({ x: null, y: 'Euro' })
  })

  it('has the channels that are not automatic', () => {
    const draft = draftOf(form({ channels: { value: ['#3', null], split: ['#2'] } }), kind())!
    expect(draft.subplots[0]!.channels).toEqual({ value: ['#3', null] }) // (a channel the kind does not have goes)
  })

  it('may read cells that were all deleted', () => {
    const draft = draftOf(form({ source: { kind: 'gone' } }), kind())!
    expect(draft.subplots[0]!.source).toEqual({ gone: true, series_in: 'columns', header_row: false })
  })

  it('is none without a source or a kind', () => {
    expect(draftOf(form({ source: null }), kind())).toBeNull()
    expect(draftOf(form(), null)).toBeNull()
  })

  it("takes over a channel that says it is another kind's, both ways (Q8: a bar's Value is a scatter's Y)", () => {
    const scatter = kind({
      id: 'scatter',
      channels: [
        { id: 'x', name: 'X', required: true, many: false, accepts: ['number', 'date'], same_as: '' },
        { id: 'y', name: 'Y', required: true, many: true, accepts: ['number'], same_as: 'value' },
      ],
    })
    const said = { channels: { value: [2], category: [0] }, options: {}, axisTitles: {}, untitled: {} }
    const there = fitToKind(said, scatter, kind())
    expect(there.channels).toEqual({ y: [2] })
    expect(fitToKind({ ...there, channels: { y: [3], x: [1] } }, kind(), scatter).channels).toEqual({ value: [3] })
  })

  it('keeps an automatic option automatic', () => {
    const line = kind({ options: [{ id: 'end_names', name: 'Names at the ends of lines', default: null }] })
    expect(fitToKind({ channels: {}, options: {}, axisTitles: {}, untitled: {} }, line).options).toEqual({ end_names: null })
    expect(fitToKind({ channels: {}, options: { end_names: false }, axisTitles: {}, untitled: {} }, line).options).toEqual({ end_names: false })
  })

  it('keeps what another kind has too, and drops the rest', () => {
    const said = { channels: { value: [1], size: [2] }, options: { gridlines: false, smooth: true }, axisTitles: { x: 'Region', z: 'Depth' }, untitled: { y: true, z: true } }
    expect(fitToKind(said, kind())).toEqual({ channels: { value: [1] }, options: { gridlines: false }, axisTitles: { x: 'Region', y: '' }, untitled: { x: false, y: true } })
  })
})

describe('the form a definition says', () => {
  const spec = (extra: object = {}): ChartSpec => ({
    format: 3,
    id: 'g1',
    title: 'Sales',
    legend: false,
    subplots: [{ source: { named: 'r1', series_in: 'rows', header_row: true }, kind: 'bar', channels: { value: [2] }, options: { gridlines: false }, axis_titles: { x: null, y: '' }, ...extra }],
  })

  it('[must not break: E6.33] says the same definition again, whatever it reads', () => {
    // The key risk of changing a chart: opening it in the panel and updating it changes what nobody touched.
    const corner = (row: number, col: number) => ({ row, col, sheet: 's1', row_abs: false, col_abs: false })
    const sources = [
      { named: 'r1', series_in: 'columns', header_row: true },
      { named: 'r9', series_in: 'rows', header_row: true },
      { range: { first: corner(0, 0), last: corner(3, 1) }, series_in: 'rows', header_row: false },
      { gone: true, series_in: 'columns', header_row: false },
    ]
    for (const source of sources) {
      const draft = draftFrom(spec({ source }))
      expect(sameDraft(draftOf(formOf(draft, [NAME]), { ...kind(), channels: kind().channels }), draft)).toBe(true)
    }
    const typed = draftFrom(spec({ axis_titles: { x: 'Region', y: null } }))
    expect(sameDraft(draftOf(formOf(typed, [NAME]), kind()), typed)).toBe(true)
  })

  it('knows the name for the words about it, and a copy of the channels', () => {
    const draft = draftFrom(spec())
    const said = formOf(draft, [NAME])
    expect(said.source).toEqual({ kind: 'name', id: 'r1', name: 'Sales' })
    said.channels.value!.push(3)
    expect(draft.subplots[0]!.channels).toEqual({ value: [2] })
  })

  it('is not the same once anything differs, whatever the order of the keys', () => {
    const draft = draftFrom(spec())
    expect(sameDraft(draft, { subplots: draft.subplots, legend: false, title: 'Sales' })).toBe(true)
    expect(sameDraft(draft, { ...draft, title: 'Mine' })).toBe(false)
    expect(sameDraft(draft, draftFrom(spec({ channels: { value: [null] } })))).toBe(false)
    expect(sameDraft(draft, null)).toBe(false)
  })
})

describe('the source', () => {
  it('is gone with its sheet or its name', () => {
    const cells = { kind: 'cells' as const, sheet: 's1', r0: 0, c0: 0, r1: 1, c1: 1 }
    expect(sourceGone(cells, [{ id: 's1' }], [])).toBe(false)
    expect(sourceGone(cells, [{ id: 's2' }], [])).toBe(true)
    const name = { kind: 'name' as const, id: 'r1', name: 'renamed since' }
    expect(sourceGone(name, [], [NAME])).toBe(false)
    expect(sourceGone(name, [], [])).toBe(true)
    expect(sourceGone({ kind: 'gone' }, [{ id: 's1' }], [NAME])).toBe(true)
    expect(sourceGone(null, [], [])).toBe(false)
  })

  it('has the shape of its cells, or of what the name is on now', () => {
    expect(shapeOf({ kind: 'cells', sheet: 's1', r0: 0, c0: 0, r1: 3, c1: 0 }, [])).toEqual({ rows: 4, cols: 1 })
    expect(shapeOf({ kind: 'name', id: 'r1', name: 'Sales' }, [NAME])).toEqual({ rows: 4, cols: 2 })
    expect(shapeOf({ kind: 'name', id: 'r9', name: 'Gone' }, [NAME])).toEqual({ rows: 0, cols: 0 })
    expect(shapeOf(null, [])).toEqual({ rows: 0, cols: 0 })
  })
})

it('shows the kinds under what they are for, in the order of the catalogue', () => {
  const groups = byPurpose([kind(), kind({ id: 'line', purpose: 'Show change' }), kind({ id: 'dot' })])
  expect(groups.map((g) => [g.purpose, g.kinds.map((k) => k.id)])).toEqual([
    ['Compare categories', ['bar', 'dot']],
    ['Show change', ['line']],
  ])
})

describe('the preview', () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())
  const draft = (title: string) => ({ title, legend: true, subplots: [] }) as ChartDraft
  const flush = () => vi.advanceTimersByTimeAsync(PREVIEW_DELAY)

  it('asks once, a moment after the last change', async () => {
    const asked: string[] = []
    const shown: PreviewShown[] = []
    const preview = chartPreview(async (d) => (asked.push(d.title), { figure: FIGURE, reading: READING }), (w) => shown.push(w))
    preview.of(draft('a'))
    preview.of(draft('ab'))
    expect(asked).toEqual([])
    await flush()
    expect(asked).toEqual(['ab'])
    expect(shown).toEqual([{ what: 'figure', figure: FIGURE, reading: READING }])
  })

  it('shows why there is no chart', async () => {
    const shown: PreviewShown[] = []
    const preview = chartPreview(async () => ({ problem: 'too far' }), (w) => shown.push(w))
    preview.of(draft('a'), true)
    await flush()
    expect(shown).toEqual([{ what: 'problem', text: 'too far' }])
  })

  it('drops an answer that a later ask, another thing to say, or the end has overtaken', async () => {
    const answers: ((value: { problem: string }) => void)[] = []
    const shown: PreviewShown[] = []
    const preview = chartPreview(() => new Promise((done) => answers.push(done)), (w) => shown.push(w))
    preview.of(draft('first'), true)
    preview.of(draft('second'), true)
    answers[1]!({ problem: 'second' })
    answers[0]!({ problem: 'first' })
    await flush()
    expect(shown).toEqual([{ what: 'problem', text: 'second' }])
    preview.of(draft('third'), true)
    preview.say({ what: 'nothing' })
    answers[2]!({ problem: 'third' })
    await flush()
    expect(shown.at(-1)).toEqual({ what: 'nothing' })
    preview.of(draft('fourth'))
    preview.stop()
    await flush()
    expect(answers).toHaveLength(3)
  })
})
