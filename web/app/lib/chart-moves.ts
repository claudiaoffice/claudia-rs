// How a chart's definition follows inserted and deleted rows and columns (E6.33, D1874), for the one that is open in the
// chart panel: the server moves those in the document. The twin of `moved` and `moved_in` in `claudia_computes.charts`;
// both are tested with one list of cases (`packages/claudia-computes/tests/chart_move_cases.json`).
import { MAX_COLS, MAX_ROWS } from './cells'
import type { ChartDraft, ChartRange, Pointer, Subplot } from './charts'

/** A `structure` event of a workbook. */
export interface StructuralEdit {
  sheet: string
  axis: 'row' | 'col'
  insert: boolean
  at: number
  count: number
}

/** The cells of a name as they are before the edit, for the positions of a chart that reads it; `null` for none. */
export type CellsOfName = (id: string) => { sheet: string; row0: number; col0: number; row1: number; col1: number } | null

function mapIndex(edit: StructuralEdit, index: number): number | null {
  if (edit.insert) return index >= edit.at ? index + edit.count : index
  if (index < edit.at) return index
  return index < edit.at + edit.count ? null : index - edit.count
}

function mapSpan(edit: StructuralEdit, first: number, last: number): [number, number] | null {
  if (edit.insert) {
    if (first >= edit.at) return [first + edit.count, last + edit.count]
    return first < edit.at && edit.at <= last ? [first, last + edit.count] : [first, last]
  }
  const end = edit.at + edit.count
  const from = first - Math.max(0, Math.min(end, first) - edit.at)
  const to = last - Math.max(0, Math.min(end, last + 1) - edit.at)
  return from <= to ? [from, to] : null
}

/** A range after the edit, cut at the end of the sheet; `null` when nothing of it is left. */
export function movedRange(range: ChartRange, edit: StructuralEdit): ChartRange | null {
  if (range.first.sheet !== edit.sheet) return range
  const span = mapSpan(edit, range.first[edit.axis], range.last[edit.axis])
  const limit = edit.axis === 'row' ? MAX_ROWS : MAX_COLS
  if (!span || span[0] >= limit) return null
  return { first: { ...range.first, [edit.axis]: span[0] }, last: { ...range.last, [edit.axis]: Math.min(span[1], limit - 1) } }
}

function movedChannels(one: Subplot, edit: StructuralEdit, before: ChartRange, after: ChartRange): Subplot['channels'] {
  const along = one.source.series_in === 'rows' ? 'row' : 'col'
  if (edit.axis !== along) return one.channels
  const follow = (pointer: Pointer | null): Pointer | null => {
    if (typeof pointer !== 'number') return pointer
    const line = mapIndex(edit, before.first[along] + pointer)
    return line === null || line > after.last[along] ? null : line - after.first[along]
  }
  return Object.fromEntries(Object.entries(one.channels).map(([channel, pointers]) => [channel, pointers.map(follow)]))
}

function movedSubplot(one: Subplot, edit: StructuralEdit, cellsOf: CellsOfName): Subplot {
  const { source } = one
  if ('range' in source) {
    if (source.range.first.sheet !== edit.sheet) return one
    const { range, ...read } = source
    const after = movedRange(range, edit)
    if (!after) return { ...one, source: { ...read, gone: true }, channels: {} }
    return { ...one, source: { ...read, range: after }, channels: movedChannels(one, edit, range, after) }
  }
  const region = 'named' in source ? cellsOf(source.named) : null
  if (region?.sheet !== edit.sheet) return one
  const corner = (row: number, col: number) => ({ row, col, sheet: region.sheet })
  const before: ChartRange = { first: corner(region.row0, region.col0), last: corner(region.row1, region.col1) }
  const after = movedRange(before, edit)
  return after ? { ...one, channels: movedChannels(one, edit, before, after) } : one
}

/** A definition after the edit. */
export function movedDraft(draft: ChartDraft, edit: StructuralEdit, cellsOf: CellsOfName): ChartDraft {
  return { ...draft, subplots: draft.subplots.map((one) => movedSubplot(one, edit, cellsOf)) }
}
