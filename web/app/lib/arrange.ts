/**
 * Arranging the objects of a selection on a slide (E10.37): what they line up with and where each goes. Pure
 * arithmetic on upright boxes, so the arrange bar, its preview and the tests agree; the server applies the moves as
 * one step (`align_objects`).
 */
import { boxAround, outlineBox } from './turning'
import type { Frame, Point } from './geometry'

/** The edge or centre line a selection is aligned at. */
export type Edge = 'left' | 'centre' | 'right' | 'top' | 'middle' | 'bottom'

/** The edges in the order the arrange bar shows them. */
export const EDGES: readonly Edge[] = ['left', 'centre', 'right', 'top', 'middle', 'bottom']

/** What the objects line up with: the anchor, the box around the selection, or the slide. */
export type AlignTo = 'anchor' | 'selection' | 'slide'

/** The choices of "relative to", in the order the bar offers them. */
export const ALIGN_TO: readonly AlignTo[] = ['anchor', 'selection', 'slide']

/** A selected object as arranging sees it: the upright box around its outline, and the place its anchor holds. */
export interface Placed {
  id: string
  box: Frame
  at: Point
}

/** A new place for an object's anchor, as `move_objects` takes it. */
export interface Move {
  id: string
  x: number
  y: number
}

/** The anchor of a selection (D2502): the object the pin was moved to while it is still selected, else the object
 *  picked last; `null` with nothing selected. `selection` is in the order the objects were picked. */
export function anchorOf(selection: readonly string[], pinned: string | null): string | null {
  if (pinned !== null && selection.includes(pinned)) return pinned
  return selection.at(-1) ?? null
}

/** The box the objects line up with. One object alone has nothing to line up with but the slide. */
export function referenceBox(to: AlignTo, placed: readonly Placed[], anchor: string | null, slide: Frame): Frame {
  if (placed.length < 2 || to === 'slide') return slide
  if (to === 'selection') return boxAround(placed.map((p) => p.box))
  return placed.find((p) => p.id === anchor)?.box ?? boxAround(placed.map((p) => p.box))
}

/** Where `edge` lies on `box`; a centre line on an odd size is rounded down, as `outlineBox` rounds. */
export function alignedAt(edge: Edge, box: Frame): number {
  switch (edge) {
    case 'left':
      return box.x
    case 'centre':
      return box.x + Math.floor(box.w / 2)
    case 'right':
      return box.x + box.w
    case 'top':
      return box.y
    case 'middle':
      return box.y + Math.floor(box.h / 2)
    case 'bottom':
      return box.y + box.h
  }
}

const HORIZONTAL: ReadonlySet<Edge> = new Set(['left', 'centre', 'right'])

/** The moves that put `edge` of every object on the same line of `reference`; an object already there is left out. */
export function alignMoves(placed: readonly Placed[], edge: Edge, reference: Frame): Move[] {
  const line = alignedAt(edge, reference)
  const across = HORIZONTAL.has(edge)
  return placed.flatMap((p) => {
    const by = line - alignedAt(edge, p.box)
    if (by === 0) return []
    return [{ id: p.id, x: p.at.x + (across ? by : 0), y: p.at.y + (across ? 0 : by) }]
  })
}

/** What hovering or focusing a button of the bar shows before anything moves: a ghost where each object that would move
 *  will lie (the upright box around its outline), and the line they meet at, `across` the slide for tops, middles and
 *  bottoms, down it for the others. In slide units. */
export interface Preview {
  ghosts: { id: string; box: Frame }[]
  /** The line aligned objects meet at; none for a distribution. */
  line: { across: boolean; at: number } | null
}

/** The ghosts of `moves`: where the outline of each object moved will lie. */
export function movesPreview(placed: readonly Placed[], moves: readonly Move[]): Preview {
  const ghosts = moves.map((m) => {
    const p = placed.find((q) => q.id === m.id)!
    return { id: m.id, box: { ...p.box, x: p.box.x + m.x - p.at.x, y: p.box.y + m.y - p.at.y } }
  })
  return { ghosts, line: null }
}

/** The preview of aligning `placed` at `edge` of `reference`; the same moves as `alignMoves`, so what is shown is what a
 *  click does. */
export function alignPreview(placed: readonly Placed[], edge: Edge, reference: Frame): Preview {
  const { ghosts } = movesPreview(placed, alignMoves(placed, edge, reference))
  return { ghosts, line: { across: !HORIZONTAL.has(edge), at: alignedAt(edge, reference) } }
}

/** The direction a selection is distributed in: left to right, or top to bottom. */
export type Axis = 'across' | 'down'

/** The directions in the order the arrange bar shows them. */
export const AXES: readonly Axis[] = ['across', 'down']

/** What *Same …* makes the objects alike in. */
export type Measure = 'width' | 'height' | 'size'

/** The measures in the order the arrange bar shows them. */
export const MEASURES: readonly Measure[] = ['width', 'height', 'size']

/** What a button of the arrange bar does: align at an edge, distribute in a direction, or make alike in a measure. */
export type Arrangement = { edge: Edge } | { axis: Axis } | { measure: Measure }

/** A selected object as sizing sees it: its own frame on the slide (not its turned outline), its turn, and the
 *  proportions it keeps (width over height), if it keeps any. */
export interface Sized {
  id: string
  frame: Frame
  rotation: number
  aspect: number | null
}

/** A new size for an object, its top-left corner kept, as `size_objects` takes it. */
export interface Resize {
  id: string
  w: number
  h: number
}

/** The new sizes that make the objects alike in `measure` (D2504): as the anchor, or relative to the selection or the
 *  slide as the widest width and the tallest height. An object that keeps its proportions takes the width asked (the
 *  height, for the same height) and the other follows. An object already that size is left out. */
export function sizeResizes(sized: readonly Sized[], measure: Measure, to: AlignTo, anchor: string | null): Resize[] {
  const model = to === 'anchor' ? sized.find((o) => o.id === anchor)?.frame : undefined
  const w = model?.w ?? Math.max(...sized.map((o) => o.frame.w))
  const h = model?.h ?? Math.max(...sized.map((o) => o.frame.h))
  return sized.flatMap((o) => {
    let size = { w: measure === 'height' ? o.frame.w : w, h: measure === 'width' ? o.frame.h : h }
    if (o.aspect) {
      size = measure === 'height' ? { w: Math.max(1, Math.round(h * o.aspect)), h } : { w, h: Math.max(1, Math.round(w / o.aspect)) }
    }
    if (size.w === o.frame.w && size.h === o.frame.h) return []
    return [{ id: o.id, ...size }]
  })
}

/** The ghosts of `resizes`: the box around each resized object's outline, its top-left corner kept. */
export function sizePreview(sized: readonly Sized[], resizes: readonly Resize[]): Preview {
  const ghosts = resizes.map((r) => {
    const o = sized.find((q) => q.id === r.id)!
    return { id: r.id, box: outlineBox({ ...o.frame, w: r.w, h: r.h }, o.rotation) }
  })
  return { ghosts, line: null }
}

/** The moves that space the objects out along `axis` (D2503), in the order they lie there (by their left or top edge).
 *  `gap` null spaces them evenly: the outer objects stay, or go to the slide's edges relative to the slide. A fixed
 *  `gap` in slide units keeps the anchor (relative to the anchor), the first object (the selection), or centres the
 *  row on the slide. Gaps are whole units, the first ones a unit wider where the room does not divide evenly. */
export function distributeMoves(placed: readonly Placed[], axis: Axis, gap: number | null, to: AlignTo, anchor: string | null, slide: Frame): Move[] {
  if (placed.length < 2) return []
  const across = axis === 'across'
  const start = (b: Frame) => (across ? b.x : b.y)
  const size = (b: Frame) => (across ? b.w : b.h)
  const row = [...placed].sort((p, q) => start(p.box) - start(q.box))
  const sizes = row.reduce((sum, p) => sum + size(p.box), 0)
  const gaps = row.slice(1).map(() => gap ?? 0)
  let first: number
  if (gap === null) {
    const from = to === 'slide' ? start(slide) : start(row[0]!.box)
    const until = to === 'slide' ? start(slide) + size(slide) : start(row.at(-1)!.box) + size(row.at(-1)!.box)
    const room = until - from - sizes
    const each = Math.floor(room / gaps.length)
    const wider = room - each * gaps.length
    gaps.forEach((_, i) => (gaps[i] = each + (i < wider ? 1 : 0)))
    first = from
  } else if (to === 'slide') {
    first = start(slide) + Math.floor((size(slide) - sizes - gap * gaps.length) / 2)
  } else {
    // the object that stays: the anchor, or the first; the first then lies as far before it as the row needs
    const k = to === 'anchor' ? Math.max(0, row.findIndex((p) => p.id === anchor)) : 0
    first = start(row[k]!.box) - row.slice(0, k).reduce((sum, p) => sum + size(p.box) + gap, 0)
  }
  let at = first
  return row.flatMap((p, i) => {
    const by = at - start(p.box)
    at += size(p.box) + (gaps[i] ?? 0)
    if (by === 0) return []
    return [{ id: p.id, x: p.at.x + (across ? by : 0), y: p.at.y + (across ? 0 : by) }]
  })
}

/** Where the arrange bar lies, in screen pixels on the slide: above the selection's box when there is room, else below
 *  it, else over its top; never past the right edge. The slide clips what lies outside it, so the bar stays on it.
 *  `box` is the selection's box in screen pixels, `gap` the room kept between the two (for the anchor's pin). */
export function barPlace(box: Frame, slide: { w: number; h: number }, bar: { w: number; h: number }, gap: number): { left: number; top: number } {
  const above = box.y - gap - bar.h
  const below = box.y + box.h + gap
  const top = above >= 0 ? above : below + bar.h <= slide.h ? below : box.y + gap
  return { left: Math.max(0, Math.min(box.x, slide.w - bar.w)), top }
}
