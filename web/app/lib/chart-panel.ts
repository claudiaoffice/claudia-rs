// What the chart panel knows (E6.33, D1865), apart from how it looks: the draft a person makes, what is wrong with its
// source, and the preview that follows it. Nothing here knows a single chart kind: the kind's entry of the catalogue says
// which options and axes there are (D1860).
import { chartRange, type ChartDraft, type ChartFigure, type ChartKind } from './charts'
import { latest } from './search'
import type { NameInfo } from './names'

/** The source a person chose: cells of a sheet, or a name; `null` for none yet. */
export type PanelSource =
  | { kind: 'cells'; sheet: string; r0: number; c0: number; r1: number; c1: number }
  | { kind: 'name'; name: string; scope: string | null }

export interface PanelForm {
  source: PanelSource | null
  chartKind: string
  seriesIn: 'columns' | 'rows'
  headerRow: boolean
  title: string
  legend: boolean
  options: Record<string, boolean>
  axisTitles: Record<string, string>
}

/** The options and axis titles a kind starts with; what was set for another kind stays where this one has it too. */
export function fitToKind(form: Pick<PanelForm, 'options' | 'axisTitles'>, kind: ChartKind): Pick<PanelForm, 'options' | 'axisTitles'> {
  return {
    options: Object.fromEntries(kind.options.map((o) => [o.id, form.options[o.id] ?? o.default])),
    axisTitles: Object.fromEntries(kind.axes.map((a) => [a.id, form.axisTitles[a.id] ?? ''])),
  }
}

/** The draft a form says, or `null` while there is no source or no kind. A name is a table, so it has its header row. */
export function draftOf(form: PanelForm, kind: ChartKind | null): ChartDraft | null {
  const s = form.source
  if (!s || !kind) return null
  const where = s.kind === 'name' ? { name: s.name, scope: s.scope } : { range: chartRange(s.sheet, s.r0, s.c0, s.r1, s.c1) }
  const { options, axisTitles } = fitToKind(form, kind)
  const trimmed = Object.fromEntries(Object.entries(axisTitles).map(([axis, text]) => [axis, text.trim()]))
  return {
    title: form.title.trim(),
    legend: form.legend,
    subplots: [
      {
        source: { ...where, series_in: form.seriesIn, header_row: s.kind === 'name' || form.headerRow },
        kind: kind.id,
        options,
        axis_titles: trimmed,
      },
    ],
  }
}

/** Whether a source that was chosen is gone: its sheet or its name was deleted meanwhile. */
export function sourceGone(source: PanelSource | null, sheets: { id: string }[], names: NameInfo[]): boolean {
  if (!source) return false
  if (source.kind === 'cells') return !sheets.some((sheet) => sheet.id === source.sheet)
  return !names.some((n) => n.name.toLowerCase() === source.name.toLowerCase() && n.scope === source.scope)
}

/** Whether a source has more than one row or column: what can be a header, and what can be series. */
export function shapeOf(source: PanelSource | null, names: NameInfo[]): { rows: number; cols: number } {
  if (!source) return { rows: 0, cols: 0 }
  if (source.kind === 'cells') return { rows: source.r1 - source.r0 + 1, cols: source.c1 - source.c0 + 1 }
  const region = names.find((n) => n.name.toLowerCase() === source.name.toLowerCase() && n.scope === source.scope)?.region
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
export type PreviewShown = { what: 'figure' | 'sample'; figure: ChartFigure } | { what: 'problem'; text: string } | { what: 'nothing' }

export const PREVIEW_DELAY = 200 // milliseconds after the last change

/** The preview of a draft: asks a moment after a change, and drops an answer that a later ask has overtaken. */
export function chartPreview(
  ask: (draft: ChartDraft) => Promise<{ figure: ChartFigure } | { problem: string }>,
  shown: (what: PreviewShown) => void,
) {
  const newest = latest<{ figure: ChartFigure } | { problem: string }>()
  let timer: ReturnType<typeof setTimeout> | undefined
  let round = 0

  async function run(draft: ChartDraft, mine: number) {
    const answer = await newest(() => ask(draft))
    if (answer === null || mine !== round) return
    shown('figure' in answer ? { what: 'figure', figure: answer.figure } : { what: 'problem', text: answer.problem })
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
