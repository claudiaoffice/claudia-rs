// What a key does in the sheet grid, and in the field a cell is typed in. Pure: `SheetGrid.vue` turns the answer into
// its events (the workspace moves the selection, begins an edit, clears the cells), and the keys of a selected object
// (`SheetObjectLayer.vue`) come before these.
import { VIEW_COLS } from './cells'

/** The parts of a key press that matter here (a `KeyboardEvent` is one). */
export interface KeyPress {
  key: string
  shiftKey: boolean
  ctrlKey: boolean
  metaKey: boolean
  altKey: boolean
}

/** Where the commit of a cell's edit takes the selection. */
export type CommitDirection = 'down' | 'up' | 'right' | 'left'

export type GridKeyAction =
  /** Move the selection by `rows` and `cols`; `extend` stretches it instead, `jump` goes to the edge of the data. */
  | { kind: 'move'; rows: number; cols: number; extend: boolean; jump: boolean }
  /** Begin to edit the cell. */
  | { kind: 'edit' }
  /** Clear the selected cells. */
  | { kind: 'clear' }
  | { kind: 'selectAll' }
  /** Begin to edit the cell with this character typed. */
  | { kind: 'type'; text: string }

const ARROWS: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }

const move = (rows: number, cols: number, extend = false, jump = false): GridKeyAction => ({ kind: 'move', rows, cols, extend, jump })

/** What `press` does in the grid, `pageRows` being how far Page Down goes; `null` for a key left to the browser. */
export function gridKeyAction(press: KeyPress, pageRows: number): GridKeyAction | null {
  const mod = press.ctrlKey || press.metaKey
  const arrow = ARROWS[press.key]
  if (arrow) return move(arrow[0], arrow[1], press.shiftKey, mod)
  switch (press.key) {
    case 'Tab':
      return move(0, press.shiftKey ? -1 : 1)
    case 'Enter':
      return press.shiftKey ? move(-1, 0) : { kind: 'edit' }
    case 'F2':
      return { kind: 'edit' }
    case 'PageDown':
      return move(pageRows, 0, press.shiftKey)
    case 'PageUp':
      return move(-pageRows, 0, press.shiftKey)
    case 'Home':
      return move(0, -VIEW_COLS, press.shiftKey)
    case 'Delete':
    case 'Backspace':
      return { kind: 'clear' }
  }
  if (mod && press.key.toLowerCase() === 'a') return { kind: 'selectAll' }
  if (!mod && !press.altKey && press.key.length === 1) return { kind: 'type', text: press.key }
  return null
}

export type EditorKeyAction = { kind: 'commit'; to: CommitDirection } | { kind: 'cancel' }

/** What `press` does in the field a cell is typed in: Enter and Tab keep what was typed and move on, Escape takes it
 * back; `null` for a key the field keeps. */
export function editorKeyAction(press: KeyPress): EditorKeyAction | null {
  if (press.key === 'Enter') return { kind: 'commit', to: press.shiftKey ? 'up' : 'down' }
  if (press.key === 'Tab') return { kind: 'commit', to: press.shiftKey ? 'left' : 'right' }
  if (press.key === 'Escape') return { kind: 'cancel' }
  return null
}
