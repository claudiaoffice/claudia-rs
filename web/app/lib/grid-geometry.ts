// Where the rows and columns of a sheet are drawn: their sizes, sparse like the server's own storage (D135), where
// each line starts, how large the whole grid is and which cells are in view. While a border is being dragged, the
// lines it changes are drawn at their live, not yet sent size, so the grid reflows as the pointer moves instead of
// jumping once the server answers. `SheetGrid.vue` draws with it; the pointer is read back with the same tables.
import { computed } from 'vue'
import { VIEW_COLS, VIEW_ROWS } from './cells'
import type { CellHit } from './cell-selection'
import { centredScroll } from './geometry'
import { buildSizeTable, DEFAULT_COL_WIDTH, DEFAULT_ROW_HEIGHT, indexAt, lineStart, type Axis, type SizeTable } from './line-sizes'

/** The width of the row numbers at the left of the grid. */
export const ROW_HEADER_WIDTH = 52
/** The height of the column letters at the top of the grid. */
export const COL_HEADER_HEIGHT = 26
/** How many pixels either side of the line between two headers still count as on it, for dragging it. */
const BORDER_REACH = 4

/** The rows and columns in view, first and last of each. */
export interface CellsInView {
  r0: number
  r1: number
  c0: number
  c1: number
}

/** The sizes to draw: `stored`, with the lines in `live` at the size a drag gives them. `stored` is not changed. */
export function withLiveSizes(stored: Map<number, number> | undefined, live: readonly (readonly [number, number])[]): Map<number, number> {
  if (live.length === 0) return stored ?? new Map()
  const merged = new Map(stored ?? [])
  for (const [line, size] of live) merged.set(line, size)
  return merged
}

/** The cells a viewport scrolled to (`left`, `top`) and `w` × `h` pixels large shows, the headers left out. */
export function cellsInView(rows: SizeTable, cols: SizeTable, view: { left: number; top: number; w: number; h: number }): CellsInView {
  return {
    r0: indexAt(rows, DEFAULT_ROW_HEIGHT, view.top, VIEW_ROWS),
    r1: indexAt(rows, DEFAULT_ROW_HEIGHT, view.top + view.h - COL_HEADER_HEIGHT, VIEW_ROWS),
    c0: indexAt(cols, DEFAULT_COL_WIDTH, view.left, VIEW_COLS),
    c1: indexAt(cols, DEFAULT_COL_WIDTH, view.left + view.w - ROW_HEADER_WIDTH, VIEW_COLS),
  }
}

/** The scroll along one axis that shows a stretch from `start`, `size` long, in `room` pixels scrolled to `scroll`:
 * the same scroll when all of it is in sight, else just far enough. One larger than the room shows its end. */
export function scrollToShow(start: number, size: number, scroll: number, room: number): number {
  return start < scroll ? start : Math.max(scroll, start + size - room)
}
/** `scrollToShow`, but one larger than the room shows its start (an object: its top left corner first). */
export function scrollToShowFromStart(start: number, size: number, scroll: number, room: number): number {
  return Math.min(start, scrollToShow(start, size, scroll, room))
}

/** A viewport: how far it is scrolled and how large it is, headers included. */
export interface ViewBox {
  left: number
  top: number
  w: number
  h: number
}

/** What the geometry is read from; each is called inside a `computed`, so it may read refs. */
export interface GridSizes {
  /** The row heights the server holds for the sheet (only those that are not the default). */
  rows(): Map<number, number> | undefined
  /** The column widths the server holds for the sheet. */
  cols(): Map<number, number> | undefined
  /** A border being dragged: its axis and the live size of each line it changes; `null` when none is. */
  drag(): { axis: Axis; sizes: readonly (readonly [number, number])[] } | null
  /** How far the viewport is scrolled. */
  scroll(): { left: number; top: number }
  /** How large the viewport is, headers included. */
  size(): { w: number; h: number }
}

export function useGridGeometry(sizes: GridSizes) {
  const liveOf = (axis: Axis, stored: Map<number, number> | undefined) => {
    const drag = sizes.drag()
    return withLiveSizes(stored, drag?.axis === axis ? drag.sizes : [])
  }
  const rowHeights = computed(() => liveOf('row', sizes.rows()))
  const colWidths = computed(() => liveOf('col', sizes.cols()))
  const rowTable = computed<SizeTable>(() => buildSizeTable(rowHeights.value, DEFAULT_ROW_HEIGHT))
  const colTable = computed<SizeTable>(() => buildSizeTable(colWidths.value, DEFAULT_COL_WIDTH))

  const rowHeightAt = (row: number) => rowHeights.value.get(row) ?? DEFAULT_ROW_HEIGHT
  const colWidthAt = (col: number) => colWidths.value.get(col) ?? DEFAULT_COL_WIDTH

  /** The whole grid, headers included: what the viewport scrolls over. */
  const totalW = computed(() => ROW_HEADER_WIDTH + lineStart(colTable.value, DEFAULT_COL_WIDTH, VIEW_COLS))
  const totalH = computed(() => COL_HEADER_HEIGHT + lineStart(rowTable.value, DEFAULT_ROW_HEIGHT, VIEW_ROWS))
  const range = computed(() => cellsInView(rowTable.value, colTable.value, { ...sizes.scroll(), ...sizes.size() }))

  /** Where column `col` begins in the viewport: right of the row numbers, less the scroll. */
  const x = (col: number) => ROW_HEADER_WIDTH + lineStart(colTable.value, DEFAULT_COL_WIDTH, col) - sizes.scroll().left
  /** Where row `row` begins in the viewport: below the column letters, less the scroll. */
  const y = (row: number) => COL_HEADER_HEIGHT + lineStart(rowTable.value, DEFAULT_ROW_HEIGHT, row) - sizes.scroll().top

  /** Where the far border of line `line` (a column's right, a row's bottom) is drawn in the viewport. */
  const borderAt = (axis: Axis, line: number) => (axis === 'col' ? x(line) + colWidthAt(line) : y(line) + rowHeightAt(line))

  /** The line whose far border is within `BORDER_REACH` pixels of `pos` (viewport pixels along `axis`), if any: a
   * press there in the headers resizes it. */
  function borderNear(axis: Axis, pos: number): number | null {
    const [table, base, header, scrolled, limit] =
      axis === 'col'
        ? [colTable.value, DEFAULT_COL_WIDTH, ROW_HEADER_WIDTH, sizes.scroll().left, VIEW_COLS]
        : [rowTable.value, DEFAULT_ROW_HEIGHT, COL_HEADER_HEIGHT, sizes.scroll().top, VIEW_ROWS]
    const near = indexAt(table, base, pos - header + scrolled, limit)
    for (const line of [near - 1, near]) {
      if (line >= 0 && line < limit && Math.abs(pos - borderAt(axis, line)) <= BORDER_REACH) return line
    }
    return null
  }

  /** The cell under the point (`px`, `py`) of the viewport, and whether it is on the row numbers or column letters. */
  function cellAtPoint(px: number, py: number): CellHit {
    const { left, top } = sizes.scroll()
    return {
      row: indexAt(rowTable.value, DEFAULT_ROW_HEIGHT, py - COL_HEADER_HEIGHT + top, VIEW_ROWS),
      col: indexAt(colTable.value, DEFAULT_COL_WIDTH, px - ROW_HEADER_WIDTH + left, VIEW_COLS),
      rowHead: px < ROW_HEADER_WIDTH,
      colHead: py < COL_HEADER_HEIGHT,
    }
  }

  const colStart = (col: number) => lineStart(colTable.value, DEFAULT_COL_WIDTH, col)
  const rowStart = (row: number) => lineStart(rowTable.value, DEFAULT_ROW_HEIGHT, row)

  /** The scroll of `view` that shows cell (`row`, `col`), along the axes asked for. */
  function scrollToCell(row: number, col: number, view: ViewBox, along: { vertically: boolean; horizontally: boolean }) {
    return {
      left: along.horizontally ? scrollToShow(colStart(col), colWidthAt(col), view.left, view.w - ROW_HEADER_WIDTH) : view.left,
      top: along.vertically ? scrollToShow(rowStart(row), rowHeightAt(row), view.top, view.h - COL_HEADER_HEIGHT) : view.top,
    }
  }

  /** The scroll of `view` that puts cell (`row`, `col`) in the middle when it is out of sight (D553); `null` along an
   * axis where it is in sight already. */
  function centreOn(row: number, col: number, view: ViewBox) {
    return {
      left: centredScroll(colStart(col), colWidthAt(col), view.left, view.w, ROW_HEADER_WIDTH),
      top: centredScroll(rowStart(row), rowHeightAt(row), view.top, view.h, COL_HEADER_HEIGHT),
    }
  }

  return { rowTable, colTable, rowHeightAt, colWidthAt, totalW, totalH, range, x, y, borderAt, borderNear, cellAtPoint, scrollToCell, centreOn }
}

export type GridGeometry = ReturnType<typeof useGridGeometry>
