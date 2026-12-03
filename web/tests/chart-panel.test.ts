// The chart panel's draft, its source and the preview that follows it (E6.33, D1863, D1865).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { byPurpose, chartPreview, draftOf, fitToKind, PREVIEW_DELAY, shapeOf, sourceGone, type PanelForm, type PreviewShown } from '~/lib/chart-panel'
import type { ChartDraft, ChartKind } from '~/lib/charts'
import type { NameInfo } from '~/lib/names'

const FIGURE = { data: [], layout: {} }
const kind = (extra: Partial<ChartKind> = {}): ChartKind => ({
  id: 'bar',
  purpose: 'Compare categories',
  name: 'Bar',
  channels: [],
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
  options: {},
  axisTitles: { x: ' Region ' },
  ...extra,
})
const NAME = { name: 'Sales', scope: null, region: { sheet: 's1', row0: 0, col0: 0, row1: 3, col1: 1 } } as NameInfo

describe('the draft a form says', () => {
  it('names the cells, trims what was typed, and has every option and axis of the kind', () => {
    const draft = draftOf(form(), kind())!
    expect(draft).toMatchObject({ title: 'Sales', legend: true })
    const [one] = draft.subplots
    expect(one).toMatchObject({ kind: 'bar', options: { gridlines: true }, axis_titles: { x: 'Region', y: '' } })
    expect(one!.source).toMatchObject({ header_row: false, series_in: 'columns', range: { first: { row: 0, col: 0, sheet: 's1' }, last: { row: 3, col: 1 } } })
  })

  it('gives a name its header row, whatever the tick says', () => {
    const draft = draftOf(form({ source: { kind: 'name', name: 'Sales', scope: null } }), kind())!
    expect(draft.subplots[0]!.source).toEqual({ name: 'Sales', scope: null, series_in: 'columns', header_row: true })
  })

  it('is none without a source or a kind', () => {
    expect(draftOf(form({ source: null }), kind())).toBeNull()
    expect(draftOf(form(), null)).toBeNull()
  })

  it('keeps what another kind has too, and drops the rest', () => {
    const said = { options: { gridlines: false, smooth: true }, axisTitles: { x: 'Region', z: 'Depth' } }
    expect(fitToKind(said, kind())).toEqual({ options: { gridlines: false }, axisTitles: { x: 'Region', y: '' } })
  })
})

describe('the source', () => {
  it('is gone with its sheet or its name', () => {
    const cells = { kind: 'cells' as const, sheet: 's1', r0: 0, c0: 0, r1: 1, c1: 1 }
    expect(sourceGone(cells, [{ id: 's1' }], [])).toBe(false)
    expect(sourceGone(cells, [{ id: 's2' }], [])).toBe(true)
    const name = { kind: 'name' as const, name: 'sales', scope: null }
    expect(sourceGone(name, [], [NAME])).toBe(false)
    expect(sourceGone(name, [], [])).toBe(true)
    expect(sourceGone(null, [], [])).toBe(false)
  })

  it('has the shape of its cells, or of what the name is on now', () => {
    expect(shapeOf({ kind: 'cells', sheet: 's1', r0: 0, c0: 0, r1: 3, c1: 0 }, [])).toEqual({ rows: 4, cols: 1 })
    expect(shapeOf({ kind: 'name', name: 'Sales', scope: null }, [NAME])).toEqual({ rows: 4, cols: 2 })
    expect(shapeOf({ kind: 'name', name: 'Gone', scope: null }, [NAME])).toEqual({ rows: 0, cols: 0 })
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
    const preview = chartPreview(async (d) => (asked.push(d.title), { figure: FIGURE }), (w) => shown.push(w))
    preview.of(draft('a'))
    preview.of(draft('ab'))
    expect(asked).toEqual([])
    await flush()
    expect(asked).toEqual(['ab'])
    expect(shown).toEqual([{ what: 'figure', figure: FIGURE }])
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
