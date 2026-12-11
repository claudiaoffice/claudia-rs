// Charts (E6.6): the definition of a chart (`claudia_computes.ChartSpec`), shown by the chart object on a sheet or a
// slide (E6.31, D1475) — the client half of the shared object layer's `chart` kind (`lib/objects.ts`). Plotly itself
// (the chart library, D33/D42) is only loaded by the component that actually draws a figure; this module is just the
// wire shapes and the range-building helper, so it costs nothing to import from code that only lists or edits
// definitions.

/** One corner of a chart's range: always on a named sheet (unlike a formula, a definition has no "current
 * sheet" to default to — `claudia_computes.charts`'s own module docstring says why). */
export interface ChartCellRef {
  row: number
  col: number
  sheet: string
}
export interface ChartRange {
  first: ChartCellRef
  last: ChartCellRef
}

/** A cell range as `insertChart`/`updateChart` want it, from two corners in any order. */
export function chartRange(sheet: string, r0: number, c0: number, r1: number, c1: number): ChartRange {
  const ref = (row: number, col: number): ChartCellRef => ({ row, col, sheet })
  return { first: ref(Math.min(r0, r1), Math.min(c0, c1)), last: ref(Math.max(r0, r1), Math.max(c0, c1)) }
}

/** Where a subplot's cells come from: cells, or the id of the name of a named range, table or `SQL()` result the chart
 * reads live (E6.5), or cells that were all deleted. */
export type ChartWhere = { range: ChartRange } | { named: string } | { gone: true }

/** What a channel points to a column by (D1873): the id of a table's column, the name of a result's, else a position. */
export type Pointer = string | number

/** A subplot's source: where, and how the cells are read. `header_row` says whether the first row is a header (the
 * series' names, or the category labels when `series_in` is "rows") rather than a row of data like every other (D208);
 * the first column goes by the source's own shape. */
export type ChartSource = ChartWhere & { series_in: 'columns' | 'rows'; header_row: boolean }

/** One picture a chart is made of (D1861). `options` and `axis_titles` are those of the kind (`ChartKind`): an option is
 * `null` while it is automatic (D1925); an axis title
 * is words, `''` for none or `null` for the automatic one (D1875). A channel that is not there is automatic; `null` in
 * one is a column that was deleted. */
export interface Subplot {
  source: ChartSource
  kind: string
  channels: Record<string, (Pointer | null)[]>
  options: Record<string, OptionValue>
  axis_titles: Record<string, string | null>
}

/** What `insertChart` and `preview_figure` take: the id and format are the server's to assign (`apps/computes`). */
export interface ChartDraft {
  title: string
  legend: boolean
  subplots: Subplot[]
}

/** A chart definition as the server stores and sends it (`charts`, the `chart` event) — a `ChartDraft` plus
 * the id and format it was given. Not itself placed anywhere: a chart object (`ObjectBody.chart`) shows it. */
export interface ChartSpec extends ChartDraft {
  format: number
  id: string
}

export type ColumnType = 'number' | 'date' | 'category'

/** A channel of a kind: `accepts` are the types of column it takes. The last one of every kind, `split`, is unset unless
 * somebody chooses a column for it (D1871). */
export interface ChannelInfo {
  id: string
  name: string
  required: boolean
  many: boolean
  accepts: ColumnType[]
  /** the channel of other kinds whose columns this one takes over when the kind is changed; `''` for none */
  same_as: string
}

/** What a chart read (`preview_figure`): the columns of its source (`pointer` `null` for one that cannot be chosen),
 * which of them, by number, fill each channel and which are left out, the automatic axis titles, and what there is to
 * say of it (`blocks`: there is nothing to draw). */
export interface ChartReading {
  columns: { pointer: Pointer | null; name: string; type: ColumnType }[]
  channels: Record<string, number[]>
  left_out: number[]
  axis_titles: Record<string, string>
  /** what each option of the kind is for this chart, an automatic one by its rule */
  options: Record<string, OptionValue>
  problems: { text: string; hint: string; blocks: boolean }[]
}

/** An entry of the catalogue of chart kinds (`chart_kinds`, D1860), in the person's language. */
export interface ChartKind {
  id: string
  purpose: string
  name: string
  channels: ChannelInfo[]
  /** `default` `null`: automatic, by a rule of the kind (D1925), or a number the kind works out (a bin width, D1940) */
  options: ChartOption[]
  axes: { id: string; name: string }[]
  sample: ChartFigure
  /** The formats a window sends a picture of such a chart for with an export (D1942) */
  pictures?: string[]
}

/** What an option holds: yes or no, a number (`null`: the kind works it out), or the id of one of its choices. */
export type OptionValue = boolean | number | string | null

/** An option of a kind: yes or no, a number, or one of its `choices` (D1944). */
export interface ChartOption {
  id: string
  name: string
  default: OptionValue
  type?: 'yes' | 'number' | 'choice'
  choices?: { id: string; name: string }[]
}

/** A chart's Plotly figure (`chart_figure`'s answer): `data` is one trace per series, `layout` the titles,
 * legend and gridlines — built once by the server from a `ChartSpec` plus its sheet's live cells, so every
 * client draws the same picture (`e0-3-web-surface-notes.md`). Loosely typed on purpose: this module does not
 * otherwise know Plotly's own types, and a figure is handed to `Plotly.newPlot` exactly as it arrives. */
export interface ChartFigure {
  data: Record<string, unknown>[]
  layout: Record<string, unknown>
}

/** The room around a chart's plot, in pixels: the same on the screen and on paper, with more where the figure asks
 * for it (the names at the ends of lines, D1925). */
export function marginOf(figure: ChartFigure): { t: number; r: number; b: number; l: number } {
  return { t: 32, r: 16, b: 36, l: 48, ...(figure.layout.margin as object | undefined) }
}

/** Where a chart view gets its figure (computes' session): the one at hand, and asking for it. */
export interface ChartFigures {
  /** The cached figure of a definition, or `null` while it has not come yet. */
  figureOf(chartId: string): ChartFigure | null
  /** Ask for a definition's figure, unless it is at hand; with `force`, ask again. */
  ensureFigure(chartId: string, force?: boolean): Promise<void>
}

/** Whether a sheet's changed positions could change a chart's own figure: same sheet, and at least one
 * position inside its range. Used to decide whether a `cells` push event invalidates a cached figure (session's
 * own `onAppEvent`), mirroring how the `chart_figure` docstring (`claudia_server/apps/computes/charts.py`) tells a
 * client when to ask again. */
export function rangeTouchedBy(range: ChartRange, sheet: string, positions: [number, number][]): boolean {
  if (range.first.sheet !== sheet) return false
  const { first, last } = range
  return positions.some(([r, c]) => r >= first.row && r <= last.row && c >= first.col && c <= last.col)
}

/** Whether a change of cells could change what a chart draws. A source that reads a name follows whatever the name is
 * on, which may be a query result that moves: any change of cells may touch it. */
export function chartTouchedBy(spec: ChartSpec, sheet: string, positions: [number, number][]): boolean {
  return spec.subplots.some(({ source }) => 'named' in source || ('range' in source && rangeTouchedBy(source.range, sheet, positions)))
}

/** Whether a chart reads a name. */
export function readsAName(spec: ChartSpec): boolean {
  return spec.subplots.some(({ source }) => 'named' in source)
}
