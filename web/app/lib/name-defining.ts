// Defining a name for the selected cells from the name box, and the purpose of a table's rows and columns (E6.5).
import { computed, ref } from 'vue'
import { rangeLabel } from './cells'
import { guessHeader, withPurpose, type NameBoxAction, type NameDraft, type NameInfo, type NameRegion, type Purpose } from './names'
import { bounds } from './selection'
import type { SheetContext } from './sheet-context'

export interface NameDefining {
  x: number
  y: number
  name: string
  existing: NameInfo | null
  region: NameRegion
  refersTo: string
  headerGuess: boolean
}

/** `nameBox` is where the name box is on the screen: the dialog opens under it. */
export function useNameDefining(c: SheetContext, nameBox: () => { left: number; bottom: number } | null | undefined) {
  const { t, session } = c
  const state = session.state
  const defining = ref<NameDefining | null>(null)
  const tableMenu = ref<{ table: NameInfo; offset: number; x: number; y: number } | null>(null)
  const b = computed(() => bounds(c.sel.value))

  const sheetName = (id: string) => state.sheets.find((s) => s.id === id)?.name ?? ''
  /** What a name's scope is called: the workbook, or its sheet. */
  const scopeName = (scope: string | null) => (scope === null ? t('Workbook') : sheetName(scope) || t('Sheet'))

  function open(action: Extract<NameBoxAction, { kind: 'define' | 'redefine' }>) {
    if (c.readonly()) return session.tellLookOnly()
    const box = nameBox()
    const { r0, r1, c0, c1 } = b.value
    const region: NameRegion = { sheet: state.activeSheet, row0: r0, col0: c0, row1: r1, col1: c1 }
    // the first two rows say whether the first is a header
    const rows = Math.min(2, r1 - r0 + 1)
    const kinds: (string | null)[][] = []
    const texts: string[][] = []
    for (let r = 0; r < rows; r++) {
      kinds.push([])
      texts.push([])
      for (let col = c0; col <= c1; col++) {
        const one = session.cell(state.activeSheet, r0 + r, col)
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
      c.grid()?.focus()
    }
  }

  function openTableMenu(table: NameInfo, offset: number, x: number, y: number) {
    tableMenu.value = { table, offset, x, y }
  }
  async function pickPurpose(offset: number | null, purpose: Purpose) {
    const opened = tableMenu.value
    tableMenu.value = null
    if (opened) await session.defineName(withPurpose(opened.table, offset, purpose))
  }

  return { defining, tableMenu, scopeName, open, define, openTableMenu, pickPurpose }
}
