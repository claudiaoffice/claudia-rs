import { describe, expect, it } from 'vitest'
import { ref } from 'vue'
import { VIEW_COLS, VIEW_ROWS } from '~/lib/cells'
import { COL_HEADER_HEIGHT, ROW_HEADER_WIDTH, cellsInView, scrollToShow, scrollToShowFromStart, useGridGeometry, withLiveSizes } from '~/lib/grid-geometry'
import { buildSizeTable, DEFAULT_COL_WIDTH as W, DEFAULT_ROW_HEIGHT as H } from '~/lib/line-sizes'

describe('the sizes drawn while a border is dragged', () => {
  it('are the stored ones, with the lines being dragged at their live size', () => {
    const stored = new Map([[2, 40], [5, 60]])
    expect(withLiveSizes(stored, [[5, 80], [6, 80]])).toEqual(new Map([[2, 40], [5, 80], [6, 80]]))
    expect(stored).toEqual(new Map([[2, 40], [5, 60]])) // what the server said is not changed
  })

  it('are the stored ones themselves when nothing is dragged, and none when nothing is stored', () => {
    const stored = new Map([[1, 30]])
    expect(withLiveSizes(stored, [])).toBe(stored)
    expect(withLiveSizes(undefined, [])).toEqual(new Map())
  })
})

describe('the cells in view', () => {
  const rows = buildSizeTable(new Map([[0, 2 * H]]), H) // the first row is twice as high
  const cols = buildSizeTable(undefined, W)

  it('run from the line at the scroll position to the one at the far edge, the headers left out', () => {
    expect(cellsInView(rows, cols, { left: 0, top: 0, w: ROW_HEADER_WIDTH + 3 * W, h: COL_HEADER_HEIGHT + 4 * H })).toEqual({
      r0: 0,
      r1: 3, // the first row takes two rows' room: rows 0 to 3 fill five
      c0: 0,
      c1: 3,
    })
  })

  it('follow the scroll', () => {
    expect(cellsInView(rows, cols, { left: 2 * W, top: 2 * H, w: ROW_HEADER_WIDTH + W, h: COL_HEADER_HEIGHT + H })).toMatchObject({ r0: 1, c0: 2 })
  })
})

describe('useGridGeometry [must not break: E11.9]', () => {
  // The key risk of moving the grid's geometry out of SheetGrid: cells, headers and objects are drawn at other places
  // than the pointer and the server reckon with, or a dragged border does not move the lines after it.
  function setup() {
    const rows = ref<Map<number, number> | undefined>(new Map([[1, 50]]))
    const cols = ref<Map<number, number> | undefined>(undefined)
    const drag = ref<{ axis: 'row' | 'col'; sizes: [number, number][] } | null>(null)
    const scroll = ref({ left: 0, top: 0 })
    const size = ref({ w: 800, h: 600 })
    const grid = useGridGeometry({
      rows: () => rows.value,
      cols: () => cols.value,
      drag: () => drag.value,
      scroll: () => scroll.value,
      size: () => size.value,
    })
    return { grid, rows, cols, drag, scroll }
  }

  it('places a line after the sizes before it, and draws it right of and below the headers, less the scroll', () => {
    const { grid, scroll } = setup()
    expect(grid.rowHeightAt(1)).toBe(50)
    expect(grid.rowHeightAt(2)).toBe(H)
    expect(grid.y(2)).toBe(COL_HEADER_HEIGHT + H + 50)
    expect(grid.x(3)).toBe(ROW_HEADER_WIDTH + 3 * W)
    scroll.value = { left: 10, top: 20 }
    expect(grid.x(3)).toBe(ROW_HEADER_WIDTH + 3 * W - 10)
    expect(grid.y(2)).toBe(COL_HEADER_HEIGHT + H + 50 - 20)
  })

  it('draws the lines a drag changes at their live size, only on the axis dragged', () => {
    const { grid, drag } = setup()
    drag.value = { axis: 'col', sizes: [[0, 200]] }
    expect(grid.colWidthAt(0)).toBe(200)
    expect(grid.x(1)).toBe(ROW_HEADER_WIDTH + 200)
    expect(grid.rowHeightAt(0)).toBe(H) // a column's drag leaves the rows as they are
    drag.value = null
    expect(grid.colWidthAt(0)).toBe(W)
  })

  it('is as large as the whole sheet, headers included', () => {
    const { grid } = setup()
    expect(grid.totalW.value).toBe(ROW_HEADER_WIDTH + VIEW_COLS * W)
    expect(grid.totalH.value).toBe(COL_HEADER_HEIGHT + (VIEW_ROWS - 1) * H + 50)
  })

  it('tells the cells in view, and follows the stored sizes as the server changes them', () => {
    const { grid, rows } = setup()
    expect(grid.range.value.r0).toBe(0)
    const before = grid.range.value.r1
    rows.value = new Map([[0, 300]])
    expect(grid.range.value.r1).toBeLessThan(before)
  })
})

describe('bringing things into view', () => {
  const view = { left: 0, top: 0, w: ROW_HEADER_WIDTH + 4 * W, h: COL_HEADER_HEIGHT + 4 * H } // four cells each way

  it('scrollToShow: unchanged when in sight, else just far enough; something larger than the room shows its end', () => {
    expect(scrollToShow(100, 50, 80, 300)).toBe(80)
    expect(scrollToShow(40, 50, 80, 300)).toBe(40) // before the view: to its start
    expect(scrollToShow(400, 50, 80, 300)).toBe(150) // after it: its end at the far edge
    expect(scrollToShow(100, 500, 80, 300)).toBe(300)
    expect(scrollToShowFromStart(100, 500, 80, 300)).toBe(100) // its start first
  })

  function grid(scroll = { left: 0, top: 0 }) {
    return useGridGeometry({ rows: () => undefined, cols: () => undefined, drag: () => null, scroll: () => scroll, size: () => ({ w: view.w, h: view.h }) })
  }

  it('the cell under a point of the viewport, and whether the point is on a header', () => {
    expect(grid().cellAtPoint(ROW_HEADER_WIDTH + 2 * W + 1, COL_HEADER_HEIGHT + 3 * H + 1)).toEqual({ row: 3, col: 2, rowHead: false, colHead: false })
    expect(grid({ left: W, top: 0 }).cellAtPoint(ROW_HEADER_WIDTH + 1, 5)).toEqual({ row: 0, col: 1, rowHead: false, colHead: true })
    expect(grid().cellAtPoint(5, COL_HEADER_HEIGHT + 1).rowHead).toBe(true)
  })

  it('a cell out of sight is scrolled to, only along the axes asked for', () => {
    expect(grid().scrollToCell(10, 6, view, { vertically: true, horizontally: true })).toEqual({ left: 3 * W, top: 7 * H })
    expect(grid().scrollToCell(10, 6, view, { vertically: false, horizontally: true })).toEqual({ left: 3 * W, top: 0 })
    expect(grid().scrollToCell(1, 1, view, { vertically: true, horizontally: true })).toEqual({ left: 0, top: 0 })
  })

  it('centring a cell out of sight puts it in the middle; one in sight stays where it is', () => {
    expect(grid().centreOn(1, 1, view)).toEqual({ left: null, top: null })
    const far = grid().centreOn(100, 50, view)
    expect(far.top).toBe(Math.round(100 * H + H / 2 - (4 * H) / 2))
    expect(far.left).toBe(Math.round(50 * W + W / 2 - (4 * W) / 2))
  })
})
