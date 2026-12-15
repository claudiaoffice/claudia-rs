// What a chart that is open in the panel reads follows inserted and deleted rows and columns as the server moves it
// (D1874): the same cases as the server's, in tests/fixtures/computes/chart_move_cases.json.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { movedDraft, type StructuralEdit } from '~/lib/chart-moves'
import { chartRange, type ChartDraft, type Pointer } from '~/lib/charts'

type Cells = [number, number, number, number]
interface Case {
  name: string
  cells: Cells
  named?: boolean
  rows?: boolean
  channels?: Record<string, (Pointer | null)[]>
  edit: ['row' | 'col', boolean, number, number]
  sheet?: string
  after?: Cells | null
  channels_after?: Record<string, (Pointer | null)[]>
}
const { cases } = JSON.parse(readFileSync(new URL('../../tests/fixtures/computes/chart_move_cases.json', import.meta.url), 'utf8')) as { cases: Case[] }

const rangeOf = ([r0, c0, r1, c1]: Cells) => chartRange('s1', r0, c0, r1, c1)

describe('a chart follows inserted and deleted rows and columns', () => {
  it.each(cases.map((one) => [one.name, one] as const))('%s', (_, one) => {
    const where = one.named ? { named: 'r1' } : { range: rangeOf(one.cells) }
    const channels = one.channels ?? {}
    const read = { series_in: one.rows ? ('rows' as const) : ('columns' as const), header_row: true }
    const draft: ChartDraft = { title: 'T', legend: true, subplots: [{ source: { ...where, ...read }, kind: 'bar', channels, options: {}, axis_titles: {} }] }
    const [axis, insert, at, count] = one.edit
    const edit: StructuralEdit = { sheet: one.sheet ?? 's1', axis, insert, at, count }
    const [row0, col0, row1, col1] = one.cells
    const after = movedDraft(draft, edit, (id) => (id === 'r1' ? { sheet: 's1', row0, col0, row1, col1 } : null)).subplots[0]!
    expect(after.channels).toEqual(one.channels_after ?? channels)
    if (!one.named) expect(after.source).toEqual(one.after ? { range: rangeOf(one.after), ...read } : { gone: true, ...read })
    expect(draft.subplots[0]!.channels).toBe(channels) // (the draft itself is left alone)
  })

  it('leaves the channels of a name that has no cells on the sheet', () => {
    const channels = { value: [2] }
    const draft: ChartDraft = { title: '', legend: true, subplots: [{ source: { named: 'r9', series_in: 'rows', header_row: true }, kind: 'bar', channels, options: {}, axis_titles: {} }] }
    expect(movedDraft(draft, { sheet: 's1', axis: 'row', insert: true, at: 0, count: 1 }, () => null).subplots[0]!.channels).toEqual(channels)
  })
})
