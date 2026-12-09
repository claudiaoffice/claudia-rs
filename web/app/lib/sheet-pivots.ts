// Pivot tables in the sheet workspace (E6.30, D624). A pivot table is a name with a place (`state.pivots`); the entries
// of Tools that work on one are off while the cursor is not in one. The field panel floats like Search & replace; the
// dialogs are made on demand.
import { computed, ref, watch } from 'vue'
import { pivotAt, valueIndexFor } from './pivots'
import type { SheetContext } from './sheet-context'

export interface PivotHost extends SheetContext {
  /** Is a sheet shown (not a slide)? */
  sheetShown: () => boolean
  /** Open the dialog for a new pivot table. */
  openNew: () => void
  /** Show a sheet. */
  showSheet: (sheet: string) => Promise<void>
}

export function useSheetPivots(c: PivotHost) {
  const { t, session } = c
  const state = session.state
  const here = computed(() => (!c.sheetShown() ? null : pivotAt(state.pivots, state.activeSheet, c.sel.value.row, c.sel.value.col)))
  /** The pivot table whose field panel is shown. */
  const panelName = ref<string | null>(null)
  const panel = computed(() => state.pivots.find((p) => p.name === panelName.value) ?? null)
  const value = ref<{ name: string; index: number } | null>(null)
  const sqlOf = ref<string | null>(null)
  const deleting = ref<string | null>(null)
  const membersOf = ref<{ name: string; field: string } | null>(null)
  watch(panel, (now) => {
    if (now === null) panelName.value = null // deleted, here or by somebody else
  })

  function openNew() {
    if (c.readonly()) return session.tellLookOnly()
    c.openNew()
  }
  /** A new pivot table was made: its sheet is shown with its field panel. */
  async function created(name: string, sheet: string) {
    if (sheet !== state.activeSheet || !c.sheetShown()) await c.showSheet(sheet)
    panelName.value = name
  }
  /** Pivot Fields: shows the panel for the pivot the cursor is in, or hides it. */
  function toggleFields() {
    if (panel.value) {
      panelName.value = null
      return c.grid()?.focus()
    }
    if (!here.value) return session.notice(t('Put the cursor in a pivot table first.'), 'warning')
    panelName.value = here.value.name
  }
  /** The settings of a value field: the one numbered `index`, or the one of the column the cursor is in. */
  function openValue(index?: number) {
    const pivot = here.value ?? panel.value
    if (!pivot || c.readonly()) return
    let at = index
    if (at === undefined) {
      const g = pivot.region
      const texts: string[] = []
      if (g && here.value) for (let r = 0; r < pivot.header_rows; r++) texts.push(String(session.cell(state.activeSheet, g.row0 + r, c.sel.value.col)?.v ?? ''))
      at = valueIndexFor(pivot, texts) ?? undefined
    }
    if (at === undefined) return session.notice(t('This pivot table has no value field yet. Put a field into Values.'), 'warning')
    value.value = { name: pivot.name, index: at }
  }
  function openSql() {
    const pivot = here.value ?? panel.value
    if (pivot) sqlOf.value = pivot.name
  }
  function openDelete() {
    const pivot = here.value
    if (pivot && !c.readonly()) deleting.value = pivot.name
  }

  return { here, panelName, panel, value, sqlOf, deleting, membersOf, openNew, created, toggleFields, openValue, openSql, openDelete }
}
