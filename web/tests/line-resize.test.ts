import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import { COL_HEADER_HEIGHT, ROW_HEADER_WIDTH, useGridGeometry } from '~/lib/grid-geometry'
import { linesToDrag, useLineResize, type LineResizeHost } from '~/lib/line-resize'
import { DEFAULT_COL_WIDTH as W, DEFAULT_ROW_HEIGHT as H, MAX_COL_WIDTH, MIN_COL_WIDTH } from '~/lib/line-sizes'
import type { Sel } from '~/lib/selection'

const allRows = (c0: number, c1: number): Sel => ({ row: 0, col: c0, row2: VIEW_ROWS - 1, col2: c1 })

describe('which lines a dragged border changes (D135)', () => {
  it('the first border of whole columns selected scales them all', () => {
    expect(linesToDrag('col', 2, allRows(2, 4))).toEqual({ first: 2, lines: [2, 3, 4] })
  })

  it('any other border, or a selection that is not of whole lines, changes its own line only', () => {
    expect(linesToDrag('col', 3, allRows(2, 4))).toEqual({ first: 3, lines: [3] })
    expect(linesToDrag('col', 2, { row: 0, col: 2, row2: 5, col2: 4 })).toEqual({ first: 2, lines: [2] })
    expect(linesToDrag('col', 2, allRows(2, 2))).toEqual({ first: 2, lines: [2] })
  })

  it('whole rows the same way', () => {
    const rows: Sel = { row: 1, col: 0, row2: 3, col2: VIEW_COLS - 1 }
    expect(linesToDrag('row', 1, rows)).toEqual({ first: 1, lines: [1, 2, 3] })
  })
})

describe('useLineResize [must not break: E11.9]', () => {
  // The key risk of moving the border drag out of SheetGrid: a drag sends other sizes than it showed, or none, or
  // keeps following the mouse after it was let go.
  const listeners = new Map<string, (event: MouseEvent) => void>()
  beforeEach(() => {
    listeners.clear()
    vi.stubGlobal('window', {
      addEventListener: (type: string, fn: (event: MouseEvent) => void) => listeners.set(type, fn),
      removeEventListener: (type: string) => listeners.delete(type),
    })
  })
  afterEach(() => vi.unstubAllGlobals())

  function setup(sel: Sel = allRows(0, 0)) {
    const stored = new Map([[1, 2 * W]])
    const sent: Array<[string, [number, number][]]> = []
    const scroll = ref({ left: 0, top: 0 })
    const late: { resize?: ReturnType<typeof useLineResize> } = {} // the grid and the drag read each other
    const grid = useGridGeometry({
      rows: () => undefined,
      cols: () => stored,
      drag: () => late.resize?.liveSizes.value ?? null,
      scroll: () => scroll.value,
      size: () => ({ w: 800, h: 600 }),
    })
    const host: LineResizeHost = {
      sel: () => sel,
      sizeOf: (axis, line) => (axis === 'col' ? (stored.get(line) ?? W) : H),
      async resize(axis, sizes) {
        sent.push([axis, sizes])
      },
      borderAt: grid.borderAt,
    }
    const resize = useLineResize(host)
    late.resize = resize
    return { resize, grid, sent }
  }
  const at = (clientX: number, clientY = 0) => ({ clientX, clientY, preventDefault: vi.fn() }) as unknown as MouseEvent

  it('follows the pointer, shows the size and the change, and sends the one change on release', async () => {
    const { resize, grid, sent } = setup()
    resize.start('col', 0, at(100))
    listeners.get('mousemove')!(at(100 + W / 2))
    expect(grid.colWidthAt(0)).toBe(1.5 * W) // the grid is drawn at the live size
    expect(resize.tag.value).toEqual({ left: ROW_HEADER_WIDTH + 1.5 * W, top: COL_HEADER_HEIGHT + 8, text: `${1.5 * W} px · +50%` })
    expect(resize.border.value).toEqual({ axis: 'col', pos: ROW_HEADER_WIDTH + 1.5 * W })
    await listeners.get('mouseup')!(at(0))
    expect(sent).toEqual([['col', [[0, 1.5 * W]]]])
    expect(resize.drag.value).toBeNull()
    expect(listeners.size).toBe(0) // the mouse is not followed any more
  })

  it('scales the other lines of a selection of whole columns by the same share', async () => {
    const { resize, sent } = setup(allRows(0, 1))
    resize.start('col', 0, at(0))
    listeners.get('mousemove')!(at(W)) // twice as wide
    await listeners.get('mouseup')!(at(0))
    expect(sent).toEqual([['col', [[0, 2 * W], [1, 4 * W]]]])
  })

  it('keeps the size within the limits of a column', () => {
    const { resize } = setup()
    resize.start('col', 0, at(500))
    listeners.get('mousemove')!(at(0))
    expect(resize.drag.value!.to).toBe(MIN_COL_WIDTH)
    listeners.get('mousemove')!(at(500 + 10 * MAX_COL_WIDTH))
    expect(resize.drag.value!.to).toBe(MAX_COL_WIDTH)
  })

  it('sends nothing when the size did not change', async () => {
    const { resize, sent } = setup()
    resize.start('col', 0, at(100))
    listeners.get('mousemove')!(at(100.2))
    await listeners.get('mouseup')!(at(0))
    expect(sent).toEqual([])
    expect(resize.drag.value).toBeNull()
  })

  it('a row: the label stands right of the row numbers, under the border', () => {
    const { resize } = setup({ row: 2, col: 0, row2: 2, col2: 0 })
    resize.start('row', 2, at(0, 50))
    listeners.get('mousemove')!(at(0, 60))
    expect(resize.tag.value).toEqual({ left: ROW_HEADER_WIDTH + 8, top: COL_HEADER_HEIGHT + 3 * H + 10, text: `${H + 10} px · +${Math.round((10 / H) * 100)}%` })
  })

  it('stop() lets go of the mouse, as when the grid goes away', () => {
    const { resize } = setup()
    resize.start('col', 0, at(0))
    resize.stop()
    expect(listeners.size).toBe(0)
  })

  it('shows nothing when no border is dragged', () => {
    const { resize } = setup()
    expect(resize.tag.value).toBeNull()
    expect(resize.border.value).toBeNull()
    expect(resize.liveSizes.value).toBeNull()
  })
})

describe('the border near a point in the headers', () => {
  it('is the far border of the line within a few pixels of it, either side, and none further off', () => {
    const grid = useGridGeometry({ rows: () => undefined, cols: () => undefined, drag: () => null, scroll: () => ({ left: 0, top: 0 }), size: () => ({ w: 800, h: 600 }) })
    const edge = ROW_HEADER_WIDTH + W // the border between columns 0 and 1
    expect(grid.borderAt('col', 0)).toBe(edge)
    expect(grid.borderNear('col', edge - 3)).toBe(0)
    expect(grid.borderNear('col', edge + 3)).toBe(0)
    expect(grid.borderNear('col', edge + 10)).toBeNull()
    expect(grid.borderNear('row', COL_HEADER_HEIGHT + H + 1)).toBe(0)
  })
})
