// What the parts of the sheet workspace (`SheetWorkspace.vue`) share: the session, the selection, the cell being typed
// in and the grid. The formula bar, the names, the query notes, the pivot tables and the charts each take this.
import type { Ref } from 'vue'
import type { Translate } from './fits/conditions'
import type { Sel } from './selection'
import type { Session } from './session'

/** The cell being typed in: where, what it holds, and where the caret stands. */
export interface EditState {
  sheet: string
  row: number
  col: number
  text: string
  caret: number
}

/** What the workspace asks of the grid (`SheetGrid.vue`) from these parts. */
export interface SheetGridApi {
  focus(): void
  selectObject(id: string): void
  showObject(id: string): void
  anchorPoint(row: number, col: number): { x: number; y: number } | null
}

export interface SheetContext {
  t: Translate
  session: Session
  sel: Ref<Sel>
  edit: Ref<EditState | null>
  readonly: () => boolean
  /** The grid, while a sheet is shown. */
  grid: () => SheetGridApi | null | undefined
}
