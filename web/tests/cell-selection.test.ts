import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import { selectionForPress, useCellSelectionDrag, type CellHit } from '~/lib/cell-selection'
import type { Sel } from '~/lib/selection'

const cell = (row: number, col: number, head: Partial<CellHit> = {}): CellHit => ({ row, col, rowHead: false, colHead: false, ...head })
const sel: Sel = { row: 1, col: 1, row2: 1, col2: 1 }

describe('what a press in the grid selects', () => {
  it('a cell', () => {
    expect(selectionForPress(cell(4, 2), sel, false)).toEqual({ row: 4, col: 2, row2: 4, col2: 2 })
  })

  it('with Shift, the selection stretched from where it began to the cell', () => {
    expect(selectionForPress(cell(4, 2), sel, true)).toEqual({ row: 1, col: 1, row2: 4, col2: 2 })
  })

  it('a column at its letter, a row at its number, everything at the corner', () => {
    expect(selectionForPress(cell(0, 3, { colHead: true }), sel, false)).toEqual({ row: 0, col: 3, row2: VIEW_ROWS - 1, col2: 3 })
    expect(selectionForPress(cell(5, 0, { rowHead: true }), sel, false)).toEqual({ row: 5, col: 0, row2: 5, col2: VIEW_COLS - 1 })
    expect(selectionForPress(cell(0, 0, { rowHead: true, colHead: true }), sel, true)).toEqual({ row: 0, col: 0, row2: VIEW_ROWS - 1, col2: VIEW_COLS - 1 })
  })
})

describe('useCellSelectionDrag [must not break: E11.9]', () => {
  // The key risk of moving the cell drag out of SheetGrid: a drag selects other cells than the pointer went over,
  // or goes on selecting after the button was let go.
  const listeners = new Map<string, (event: MouseEvent) => void>()
  beforeEach(() => {
    listeners.clear()
    vi.stubGlobal('window', {
      addEventListener: (type: string, fn: (event: MouseEvent) => void) => listeners.set(type, fn),
      removeEventListener: (type: string) => listeners.delete(type),
    })
  })
  afterEach(() => vi.unstubAllGlobals())

  function setup() {
    let current: Sel = sel
    const selected: Array<[Sel, boolean]> = []
    const drag = useCellSelectionDrag({
      sel: () => current,
      select(next, dragging) {
        selected.push([next, dragging])
        current = next
      },
      cellAt: (event) => ({ row: event.clientY, col: event.clientX }), // a cell per pixel, for the test
    })
    return { drag, selected }
  }
  const at = (col: number, row: number) => ({ clientX: col, clientY: row }) as MouseEvent

  it('selects the cell pressed, then stretches the selection over the cells the pointer goes to, until the release', () => {
    const { drag, selected } = setup()
    drag.press(cell(2, 2), false)
    expect(drag.dragging()).toBe(true)
    listeners.get('mousemove')!(at(3, 5))
    listeners.get('mousemove')!(at(3, 5)) // the same cell again: nothing new
    listeners.get('mouseup')!(at(3, 5))
    expect(selected).toEqual([
      [{ row: 2, col: 2, row2: 2, col2: 2 }, true],
      [{ row: 2, col: 2, row2: 5, col2: 3 }, true],
    ])
    expect(drag.dragging()).toBe(false)
    expect(listeners.size).toBe(0)
  })

  it('a press on a header selects its line and does not drag', () => {
    const { drag, selected } = setup()
    drag.press(cell(0, 4, { colHead: true }), false)
    expect(selected).toEqual([[{ row: 0, col: 4, row2: VIEW_ROWS - 1, col2: 4 }, false]])
    listeners.get('mousemove')!(at(7, 7))
    expect(selected).toHaveLength(1)
  })

  it('stop() lets go of the mouse, as when the grid goes away', () => {
    const { drag } = setup()
    drag.press(cell(2, 2), false)
    drag.stop()
    expect(drag.dragging()).toBe(false)
    expect(listeners.size).toBe(0)
  })
})
