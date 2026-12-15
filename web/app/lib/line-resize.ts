// Resizing rows and columns by dragging a border in the headers (D135). The rule agreed over the mockups (round 2):
// dragging the border after the first line of a selection of whole lines scales every selected line by the same
// share; any other border, that one included when a single line is selected, resizes just its own line. While the
// border is dragged the lines are drawn at their live size (`liveSizes`, read by `grid-geometry.ts`), with a
// "144 px · +50%" label beside it; the release sends one change.
import { computed, ref } from 'vue'
import { VIEW_COLS, VIEW_ROWS } from './cells'
import { COL_HEADER_HEIGHT, ROW_HEADER_WIDTH } from './grid-geometry'
import { formatPercent, lineRange, percentChange, proportionalResize, SIZE_LIMITS, type Axis } from './line-sizes'
import { bounds, type Sel } from './selection'

/** A border being dragged: the lines it changes (`first` is the one whose border it is) and how far it has gone. */
export interface LineDrag {
  axis: Axis
  first: number
  lines: number[]
  startSize: number
  startClient: number
  /** The size `first` is dragged to, within the limits of its axis. */
  to: number
}

/** Which lines dragging the far border of line `index` changes, with the selection `sel`. */
export function linesToDrag(axis: Axis, index: number, sel: Sel): { first: number; lines: number[] } {
  const b = bounds(sel)
  const whole = axis === 'col' ? sel.row === 0 && sel.row2 === VIEW_ROWS - 1 : sel.col === 0 && sel.col2 === VIEW_COLS - 1
  const lo = axis === 'col' ? b.c0 : b.r0
  const hi = axis === 'col' ? b.c1 : b.r1
  if (whole && index === lo && hi > lo) return { first: lo, lines: lineRange(lo, hi) }
  return { first: index, lines: [index] }
}

/** What the drag is told by the grid it resizes. */
export interface LineResizeHost {
  /** The selection: whole lines selected are resized together. */
  sel(): Sel
  /** The size line `line` has on the server. */
  sizeOf(axis: Axis, line: number): number
  /** Send the new sizes, `[line, size]` each. */
  resize(axis: Axis, sizes: [number, number][]): Promise<unknown>
  /** Where the far border of line `line` is drawn in the viewport. */
  borderAt(axis: Axis, line: number): number
}

/** The pointer's position along `axis`. */
const clientOn = (axis: Axis, event: MouseEvent) => (axis === 'col' ? event.clientX : event.clientY)

export function useLineResize(host: LineResizeHost) {
  const drag = ref<LineDrag | null>(null)

  /** The lines the drag changes at their live size, proportionally when several are; `null` when none is dragged. */
  const liveSizes = computed(() => {
    const d = drag.value
    if (!d) return null
    const sizes = proportionalResize(d.lines, (line) => host.sizeOf(d.axis, line), d.first, d.to, SIZE_LIMITS[d.axis])
    return { axis: d.axis, sizes }
  })

  /** A press on the far border of line `index`: the drag follows the mouse until it is let go, wherever it is. */
  function start(axis: Axis, index: number, event: MouseEvent) {
    event.preventDefault()
    const { first, lines } = linesToDrag(axis, index, host.sel())
    const startSize = host.sizeOf(axis, first)
    drag.value = { axis, first, lines, startSize, startClient: clientOn(axis, event), to: startSize }
    window.addEventListener('mousemove', move)
    window.addEventListener('mouseup', end)
  }

  function move(event: MouseEvent) {
    const d = drag.value
    if (!d) return
    const limits = SIZE_LIMITS[d.axis]
    d.to = Math.min(limits.hi, Math.max(limits.lo, d.startSize + (clientOn(d.axis, event) - d.startClient)))
  }

  /** The release: the change is sent once, if the size changed by a whole pixel. */
  async function end() {
    stop()
    const d = drag.value
    const live = liveSizes.value
    drag.value = null
    if (d && live && Math.round(d.to) !== Math.round(d.startSize)) await host.resize(d.axis, live.sizes)
  }

  /** Stop following the mouse (the release, or the grid going away). */
  function stop() {
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', end)
  }

  /** The live "144 px · +50%" label beside the dragged border (mockups 3 and 4). */
  const tag = computed(() => {
    const d = drag.value
    if (!d) return null
    const text = `${Math.round(d.to)} px · ${formatPercent(percentChange(d.startSize, d.to))}`
    const at = host.borderAt(d.axis, d.first)
    return d.axis === 'col' ? { left: at, top: COL_HEADER_HEIGHT + 8, text } : { left: ROW_HEADER_WIDTH + 8, top: at, text }
  })

  /** The border being dragged, highlighted where it is now (the ordinary grid line has moved there too). */
  const border = computed(() => {
    const d = drag.value
    return d ? { axis: d.axis, pos: host.borderAt(d.axis, d.first) } : null
  })

  return { drag, liveSizes, start, stop, tag, border }
}

export type LineResize = ReturnType<typeof useLineResize>
