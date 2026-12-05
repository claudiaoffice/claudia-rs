// What the chart panel knows (E6.33, D1865), apart from how it looks: the draft a person makes, what is wrong with its
// source, and the preview that follows it. Nothing here knows a single chart kind: the kind's entry of the catalogue says
// which options and axes there are (D1860).
import { chartRange, type ChartDraft, type ChartFigure, type ChartKind, type ChartReading, type ChartSpec, type OptionValue, type Pointer } from './charts'
import { latest } from './search'
import type { NameInfo } from './names'

/** The source a person chose: cells of a sheet, or a name by its id (`name` is for the words about it); `null` for none
 * yet. The source of a chart may be cells that were all deleted. */
export type PanelSource =
  | { kind: 'cells'; sheet: string; r0: number; c0: number; r1: number; c1: number }
  | { kind: 'name'; id: string; name: string }
  | { kind: 'gone' }

export interface PanelForm {
  source: PanelSource | null
  chartKind: string
  seriesIn: 'columns' | 'rows'
  headerRow: boolean
  title: string
  legend: boolean
  /** the channels that are not automatic */
  channels: Record<string, (Pointer | null)[]>
  /** `null`: automatic (D1925), or a number the kind works out (D1940) */
  options: Record<string, OptionValue>
  /** the typed axis titles; an empty one is automatic */
  axisTitles: Record<string, string>
  /** the axes without a title */
  untitled: Record<string, boolean>
}

type OfKind = Pick<PanelForm, 'channels' | 'options' | 'axisTitles' | 'untitled'>

/** The channels, options and axis titles a kind starts with; what was set for another kind (`before`) stays where this one
 * has it too, a channel also where one of the two says it is the other's (`same_as`: a bar's Value is a scatter's Y). */
export function fitToKind(form: OfKind, kind: ChartKind, before: ChartKind | null = null): OfKind {
  const carried = (id: string, sameAs: string) => {
    const other = before?.channels.find((c) => c.same_as === id)?.id
    return [id, sameAs, other].map((key) => (key ? form.channels[key] : undefined)).find(Boolean)
  }
  return {
    channels: Object.fromEntries(kind.channels.flatMap((c) => (carried(c.id, c.same_as) ? [[c.id, carried(c.id, c.same_as)!]] : []))),
    options: Object.fromEntries(kind.options.map((o) => [o.id, form.options[o.id] ?? o.default])),
    axisTitles: Object.fromEntries(kind.axes.map((a) => [a.id, form.axisTitles[a.id] ?? ''])),
    untitled: Object.fromEntries(kind.axes.map((a) => [a.id, form.untitled[a.id] ?? false])),
  }
}

/** The form that says a definition. */
export function formOf(definition: ChartDraft, names: NameInfo[]): PanelForm {
  const { source, kind, channels, options, axis_titles } = definition.subplots[0]!
  const titles = Object.entries(axis_titles)
  return {
    source: sourceOf(source, names),
    chartKind: kind,
    seriesIn: source.series_in,
    headerRow: source.header_row,
    title: definition.title,
    legend: definition.legend,
    channels: copied(channels),
    options: { ...options },
    axisTitles: Object.fromEntries(titles.map(([axis, text]) => [axis, text ?? ''])),
    untitled: Object.fromEntries(titles.map(([axis, text]) => [axis, text === ''])),
  }
}

/** The source of a definition as the panel has it. */
export function sourceOf(source: ChartDraft['subplots'][0]['source'], names: NameInfo[]): PanelSource {
  if ('named' in source) return { kind: 'name', id: source.named, name: names.find((n) => n.id === source.named)?.name ?? '' }
  if ('gone' in source) return { kind: 'gone' }
  const { first, last } = source.range
  return { kind: 'cells', sheet: first.sheet, r0: first.row, c0: first.col, r1: last.row, c1: last.col }
}

/** A definition without the id and format the server gave it. */
export function draftFrom({ title, legend, subplots }: ChartSpec): ChartDraft {
  return { title, legend, subplots }
}

/** Whether two definitions say the same. */
export function sameDraft(a: ChartDraft | null, b: ChartDraft | null): boolean {
  return canonical(a) === canonical(b)
}

/** As text, whatever the order of the keys (the server's and the panel's differ, and those of a cell's reference). */
function canonical(value: unknown): string {
  return JSON.stringify(value, (key, held: unknown) => {
    if (key === 'row_abs' || key === 'col_abs') return undefined
    if (held === null || typeof held !== 'object' || Array.isArray(held)) return held
    return Object.fromEntries(Object.entries(held).sort(([a], [b]) => (a < b ? -1 : 1)))
  })
}

/** The draft a form says, or `null` while there is no source or no kind. A name is a table, so it has its header row. */
export function draftOf(form: PanelForm, kind: ChartKind | null): ChartDraft | null {
  const s = form.source
  if (!s || !kind) return null
  const { channels, options, axisTitles, untitled } = fitToKind(form, kind)
  const titles = Object.fromEntries(Object.entries(axisTitles).map(([axis, text]) => [axis, untitled[axis] ? '' : text.trim() || null]))
  return {
    title: form.title.trim(),
    legend: form.legend,
    subplots: [
      {
        source: { ...whereOf(s), series_in: form.seriesIn, header_row: s.kind === 'name' || form.headerRow },
        kind: kind.id,
        channels: copied(channels),
        options,
        axis_titles: titles,
      },
    ],
  }
}

/** The channels, copied (a form is a reactive object, which nothing may keep a part of). */
function copied(channels: PanelForm['channels']): PanelForm['channels'] {
  return Object.fromEntries(Object.entries(channels).map(([channel, pointers]) => [channel, [...pointers]]))
}

function whereOf(s: PanelSource) {
  if (s.kind === 'name') return { named: s.id }
  return s.kind === 'gone' ? { gone: true as const } : { range: chartRange(s.sheet, s.r0, s.c0, s.r1, s.c1) }
}

/** Whether a source that was chosen is gone: its cells, its sheet or its name were deleted meanwhile. */
export function sourceGone(source: PanelSource | null, sheets: { id: string }[], names: NameInfo[]): boolean {
  if (!source) return false
  if (source.kind === 'cells') return !sheets.some((sheet) => sheet.id === source.sheet)
  return source.kind === 'gone' || !names.some((n) => n.id === source.id)
}

/** Whether a source has more than one row or column: what can be a header, and what can be series. */
export function shapeOf(source: PanelSource | null, names: NameInfo[]): { rows: number; cols: number } {
  if (!source) return { rows: 0, cols: 0 }
  if (source.kind === 'cells') return { rows: source.r1 - source.r0 + 1, cols: source.c1 - source.c0 + 1 }
  const region = source.kind === 'name' ? names.find((n) => n.id === source.id)?.region : null
  return region ? { rows: region.row1 - region.row0 + 1, cols: region.col1 - region.col0 + 1 } : { rows: 0, cols: 0 }
}

/** The kinds under what they are for, in the catalogue's order. */
export function byPurpose(kinds: ChartKind[]): { purpose: string; kinds: ChartKind[] }[] {
  const groups: { purpose: string; kinds: ChartKind[] }[] = []
  for (const kind of kinds) {
    const group = groups.find((g) => g.purpose === kind.purpose)
    if (group) group.kinds.push(kind)
    else groups.push({ purpose: kind.purpose, kinds: [kind] })
  }
  return groups
}

/** What the preview shows: the chart, sample data while there is no source, or why there is no chart. */
export type PreviewShown = { what: 'figure'; figure: ChartFigure; reading: ChartReading } | { what: 'sample'; figure: ChartFigure } | { what: 'problem'; text: string } | { what: 'nothing' }

/** What the server says of a draft: its figure and what was read for it, or why it is none. */
export type PreviewAnswer = { figure: ChartFigure; reading: ChartReading } | { problem: string }

export const PREVIEW_DELAY = 200 // milliseconds after the last change

/** The preview of a draft: asks a moment after a change, and drops an answer that a later ask has overtaken. */
export function chartPreview(
  ask: (draft: ChartDraft) => Promise<PreviewAnswer>,
  shown: (what: PreviewShown) => void,
) {
  const newest = latest<PreviewAnswer>()
  let timer: ReturnType<typeof setTimeout> | undefined
  let round = 0

  async function run(draft: ChartDraft, mine: number) {
    const answer = await newest(() => ask(draft))
    if (answer === null || mine !== round) return
    shown('figure' in answer ? { what: 'figure', figure: answer.figure, reading: answer.reading } : { what: 'problem', text: answer.problem })
  }

  return {
    /** Show `what` at once, and nothing that was asked before. */
    say(what: PreviewShown) {
      clearTimeout(timer)
      round++
      shown(what)
    },
    /** Ask for a draft's figure, at once or a moment after the last change. */
    of(draft: ChartDraft, now = false) {
      clearTimeout(timer)
      const mine = ++round
      if (now) return void run(draft, mine)
      timer = setTimeout(() => void run(draft, mine), PREVIEW_DELAY)
    },
    stop() {
      clearTimeout(timer)
      round++
    },
  }
}
