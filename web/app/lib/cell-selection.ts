// Selecting cells with the mouse in the sheet grid: what a press selects (a cell, a whole row or column at its header,
// everything at the corner, or with Shift the selection stretched to the cell), and the drag after a press on a cell,
// which stretches the selection over the cells the pointer goes to until the button is let go, wherever that is.
import { VIEW_COLS, VIEW_ROWS } from './cells'
import type { Sel } from './selection'

/** The cell under the pointer, and whether the pointer is on the row numbers or the column letters. */
export interface CellHit {
  row: number
  col: number
  rowHead: boolean
  colHead: boolean
}

/** The selection a press on `hit` makes; `extend` (Shift) stretches `sel` to the cell instead. */
export function selectionForPress(hit: CellHit, sel: Sel, extend: boolean): Sel {
  const { row, col } = hit
  if (hit.rowHead && hit.colHead) return { row: 0, col: 0, row2: VIEW_ROWS - 1, col2: VIEW_COLS - 1 }
  if (hit.colHead) return { row: 0, col, row2: VIEW_ROWS - 1, col2: col }
  if (hit.rowHead) return { row, col: 0, row2: row, col2: VIEW_COLS - 1 }
  if (extend) return { ...sel, row2: row, col2: col }
  return { row, col, row2: row, col2: col }
}

/** What the drag is told by the grid. */
export interface CellDragHost {
  sel(): Sel
  /** Select `next`; `dragging` while the button is still down on the cells. */
  select(next: Sel, dragging: boolean): void
  /** The cell under the pointer, wherever it is (outside the grid too: the nearest line). */
  cellAt(event: MouseEvent): { row: number; col: number } | null
}

export function useCellSelectionDrag(host: CellDragHost) {
  let dragging = false

  /** A press on `hit` (the caller has decided it is the grid's): it selects, and a press on a cell starts a drag. */
  function press(hit: CellHit, extend: boolean) {
    dragging = !hit.rowHead && !hit.colHead
    host.select(selectionForPress(hit, host.sel(), extend), dragging)
    window.addEventListener('mousemove', move)
    window.addEventListener('mouseup', stop)
  }

  function move(event: MouseEvent) {
    if (!dragging) return
    const at = host.cellAt(event)
    const sel = host.sel()
    if (at && (at.row !== sel.row2 || at.col !== sel.col2)) host.select({ ...sel, row2: at.row, col2: at.col }, true)
  }

  /** The release, or the grid going away: the selection stays as it is. */
  function stop() {
    dragging = false
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', stop)
  }

  return { press, stop, dragging: () => dragging }
}
