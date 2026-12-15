// The SQL editor of a cell, and the note under a cell that is a part of a query result or a query's failure (E6.5,
// mock 5): where the result comes from, what blocks it from spilling, or a word the query may have meant.
import { computed, ref, watch } from 'vue'
import { cellLabel, parseCell, show } from './cells'
import { blockerOf, didYouMean, replaceWord } from './names'
import { single } from './selection'
import type { SheetContext } from './sheet-context'
import { queryOfFormula } from './sql'

export interface QueryNote {
  x: number
  y: number
  row: number
  col: number
  kind: 'spill' | 'blocked' | 'sql'
  from: string
  detail: string
}

export function useQueryNotes(c: SheetContext, copy: (text: string) => Promise<void>) {
  const { t, session } = c
  const state = session.state
  const sqlEditor = ref<{ row: number; col: number; x: number; y: number; query: string; resultName: string } | null>(null)
  const note = ref<QueryNote | null>(null)
  const ownerAt = (row: number, col: number) => state.names.find((n) => n.anchor?.sheet === state.activeSheet && n.anchor.row === row && n.anchor.col === col)

  /** The cell the SQL editor writes to: the active cell, or the cell of the query that fills it when it is a part of a
   * result — with what is already in it. */
  function openSql(at?: { row: number; col: number }) {
    if (c.readonly()) return session.tellLookOnly()
    let row = at?.row ?? c.sel.value.row
    let col = at?.col ?? c.sel.value.col
    const here = session.cell(state.activeSheet, row, col)
    if (here?.spill && here.from) [row, col] = here.from
    const content = session.cell(state.activeSheet, row, col)
    const place = c.grid()?.anchorPoint(row, col)
    note.value = null
    sqlEditor.value = {
      row,
      col,
      x: place?.x ?? 120,
      y: place?.y ?? 140,
      query: queryOfFormula(content?.f) ?? '',
      resultName: ownerAt(row, col)?.name ?? '',
    }
  }

  /** What to say about the cell at `row`, `col` when it is a part of a query result or a query's failure. */
  function noteFor(row: number, col: number) {
    const content = session.cell(state.activeSheet, row, col)
    note.value = null
    if (!content || c.edit.value) return
    const place = c.grid()?.anchorPoint(row, col)
    if (!place) return
    const kind = content.spill ? 'spill' : content.t === 'error' && content.v === '#SPILL!' ? 'blocked' : content.t === 'error' && content.v === '#SQL!' ? 'sql' : null
    if (kind === null) return
    const from = content.from ? cellLabel(content.from[0], content.from[1]) : cellLabel(row, col)
    note.value = { ...place, row, col, kind, from, detail: content.d ?? '' }
  }
  watch([() => c.sel.value.row, () => c.sel.value.col, () => state.activeSheet], ([row, col]) => noteFor(row, col))

  const view = computed(() => {
    const n = note.value
    if (!n) return null
    if (n.kind === 'spill') return { kind: 'spill' as const, from: n.from }
    if (n.kind === 'blocked') {
      const blocker = blockerOf(n.detail, parseCell)
      return { kind: 'blocked' as const, detail: n.detail, blocker: blocker ? cellLabel(blocker[0], blocker[1]) : null }
    }
    return { kind: 'sql' as const, detail: n.detail, mend: didYouMean(n.detail, state.names) }
  })

  /** Select the cell that keeps a result from spilling. */
  function selectBlocker() {
    const found = blockerOf(note.value?.detail ?? '', parseCell)
    note.value = null
    if (found) c.sel.value = single(found[0], found[1])
    c.grid()?.focus()
  }

  /** Put the word the query may have meant into it. */
  async function useWord() {
    const n = note.value
    const mend = view.value?.kind === 'sql' ? view.value.mend : null
    const query = n ? queryOfFormula(session.cell(state.activeSheet, n.row, n.col)?.f) : null
    note.value = null
    if (!n || !mend || query === null) return
    await session.defineSql(state.activeSheet, n.row, n.col, replaceWord(query, mend.wrong, mend.right), ownerAt(n.row, n.col)?.name ?? null)
  }

  /** Copy the whole result a spilled cell belongs to as tab-separated values (what a paste elsewhere takes). */
  async function copyValues() {
    const n = note.value
    note.value = null
    const owner = n ? session.cell(state.activeSheet, n.row, n.col)?.from : undefined
    const name = owner ? ownerAt(owner[0], owner[1]) : undefined
    const g = name?.region
    if (!g) return session.notice(t('This result has no name to take its cells from: select them and copy (Ctrl+C).'), 'info')
    const rows: string[] = []
    for (let r = g.row0; r <= Math.min(g.row1, g.row0 + 10_000); r++) {
      const line: string[] = []
      for (let col = g.col0; col <= g.col1; col++) line.push(show(session.cell(g.sheet, r, col)))
      rows.push(line.join('\t'))
    }
    try {
      await copy(rows.join('\n'))
      session.notice(t('Copied the result as values.'), 'info')
    } catch {
      session.notice(t('The browser did not allow copying.'), 'warning')
    }
  }

  return { sqlEditor, note, view, openSql, noteFor, selectBlocker, useWord, copyValues }
}
