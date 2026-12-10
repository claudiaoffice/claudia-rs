/**
 * Arranging the objects of a selection on a slide (E10.37): what they line up with and where each goes. Pure
 * arithmetic on upright boxes, so the arrange bar, its preview and the tests agree; the server applies the moves as
 * one step (`align_objects`).
 */
import { boxAround } from './turning'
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
  line: { across: boolean; at: number }
}

/** The preview of aligning `placed` at `edge` of `reference`; the same moves as `alignMoves`, so what is shown is what a
 *  click does. */
export function alignPreview(placed: readonly Placed[], edge: Edge, reference: Frame): Preview {
  const line = alignedAt(edge, reference)
  const down = HORIZONTAL.has(edge)
  const ghosts = alignMoves(placed, edge, reference).map((m) => {
    const p = placed.find((q) => q.id === m.id)!
    return { id: m.id, box: { ...p.box, x: p.box.x + m.x - p.at.x, y: p.box.y + m.y - p.at.y } }
  })
  return { ghosts, line: { across: !down, at: line } }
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
