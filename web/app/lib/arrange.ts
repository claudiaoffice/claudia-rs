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

/** What the objects line up with: the anchor, the box around the selection, the slide, the content area (D2509) or the
 *  grid (D2510). */
export type AlignTo = 'anchor' | 'selection' | 'slide' | 'content' | 'grid'

/** The choices of "relative to", in the order the bar offers them. */
export const ALIGN_TO: readonly AlignTo[] = ['anchor', 'selection', 'slide', 'content', 'grid']

/** Whether `to` is a fixed area (the slide or the content area) rather than something the selection itself gives. */
const isArea = (to: AlignTo) => to === 'slide' || to === 'content'

/** The content area of a slide (D2509): the box around the placeholders of its layout, given as the upright boxes
 *  around their outlines; `null` for a layout without any. */
export function contentArea(placeholders: readonly Frame[]): Frame | null {
  return placeholders.length ? boxAround(placeholders) : null
}

/** The area the commands go by: the content area relative to it (the slide when the layout has none), else the
 *  slide. */
export function areaOf(to: AlignTo, slide: Frame, content: Frame | null): Frame {
  return to === 'content' ? (content ?? slide) : slide
}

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

/** The box the objects line up with; `area` is the slide, or the content area (`areaOf`). One object alone has nothing
 *  to line up with but the area. Relative to the grid each object has its own line (`gridAlignMoves`); here the grid
 *  counts as the selection. */
export function referenceBox(to: AlignTo, placed: readonly Placed[], anchor: string | null, area: Frame): Frame {
  if (placed.length < 2 || isArea(to)) return area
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

/** The moves that put `edge` of each object on the grid line nearest to it (D2510): every object its own line, `grid`
 *  units apart from the slide's top-left corner. Halfway between two lines goes to the later one, as a drag snaps
 *  (E10.15). Where the nearest line would put the object off the slide, the line on the other side is taken; an object
 *  on a line already is left out. */
export function gridAlignMoves(placed: readonly Placed[], edge: Edge, grid: number, slide: Frame): Move[] {
  const across = HORIZONTAL.has(edge)
  return placed.flatMap((p) => {
    const at = alignedAt(edge, p.box)
    const before = Math.floor(at / grid) * grid
    if (before === at) return []
    const after = before + grid
    const [start, size, from, until] = across ? [p.box.x, p.box.w, slide.x, slide.x + slide.w] : [p.box.y, p.box.h, slide.y, slide.y + slide.h]
    for (const line of at - before < after - at ? [before, after] : [after, before]) {
      const by = line - at
      if (start + by >= from && start + by + size <= until) return [{ id: p.id, x: p.at.x + (across ? by : 0), y: p.at.y + (across ? 0 : by) }]
    }
    return []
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

/** The preview of aligning `placed` at `edge` to the grid: the same moves as `gridAlignMoves`, and no one line, as each
 *  object has its own. */
export function gridAlignPreview(placed: readonly Placed[], edge: Edge, grid: number, slide: Frame): Preview {
  return movesPreview(placed, gridAlignMoves(placed, edge, grid, slide))
}

/** The direction a selection is distributed in: left to right, or top to bottom. */
export type Axis = 'across' | 'down'

/** The directions in the order the arrange bar shows them. */
export const AXES: readonly Axis[] = ['across', 'down']

/** What *Same …* makes the objects alike in. */
export type Measure = 'width' | 'height' | 'size'

/** The measures in the order the arrange bar shows them. */
export const MEASURES: readonly Measure[] = ['width', 'height', 'size']

/** What stacks, docks, fills or stretches the objects along a direction (D2505–D2507). */
export type Step = 'stack' | 'dock' | 'fill' | 'stretch'

/** The steps in the order the arrange bar shows them. */
export const STEPS: readonly Step[] = ['stack', 'dock', 'fill', 'stretch']

/** What a button of the arrange bar does: align at an edge, distribute in a direction, make alike in a measure, take a
 *  step along a direction, or swap two. */
export type Arrangement = { edge: Edge } | { axis: Axis } | { measure: Measure } | { step: Step; axis: Axis } | { swap: true }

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
 *  `gap` null spaces them evenly: the outer objects stay, or go to the edges of `area` relative to the slide or the
 *  content area. A fixed `gap` in slide units keeps the anchor (relative to the anchor), the first object (the
 *  selection, and the grid), or centres the row in `area`. Gaps are whole units, the first ones a unit wider where the
 *  room does not divide evenly. */
export function distributeMoves(placed: readonly Placed[], axis: Axis, gap: number | null, to: AlignTo, anchor: string | null, area: Frame): Move[] {
  if (placed.length < 2) return []
  const { start } = along(axis)
  const row = [...placed].sort((p, q) => start(p.box) - start(q.box))
  return laidOut(row, axis, rowPlan(row, axis, gap, to, anchor, area))
}

/** The moves that put the objects edge to edge along `axis` (D2505) in the order given, which is the order they were
 *  picked: the anchor stays (relative to the anchor), the first picked (the selection, and the grid), or the row is
 *  centred in `area` (the slide, or the content area). A row that would run out of `area` is moved back into it, as far
 *  as it fits. */
export function stackMoves(picked: readonly Placed[], axis: Axis, to: AlignTo, anchor: string | null, area: Frame): Move[] {
  if (picked.length < 2) return []
  const { start, size } = along(axis)
  const plan = rowPlan(picked, axis, 0, to, anchor, area)
  const length = picked.reduce((sum, p) => sum + size(p.box), 0)
  const first = Math.max(start(area), Math.min(plan.first, start(area) + size(area) - length))
  return laidOut(picked, axis, { ...plan, first })
}

/** The whole row of a stack, as the server is sent it (D2505): `moves`, and each other object of `picked` where it is,
 *  in the order picked. The step is then named for every object in the row ("Stacked 3 objects across"), and an
 *  object that stays is held for the step like the others (D2501). */
export function wholeRow(picked: readonly Placed[], moves: readonly Move[]): Move[] {
  return picked.map((p) => moves.find((m) => m.id === p.id) ?? { id: p.id, x: p.at.x, y: p.at.y })
}

/** The selected objects a colleague holds, each with who holds it, in the order selected (D2501): while there is one,
 *  the arrange bar arranges nothing, even when that object would stay where it is. */
export function heldAmong(selection: readonly string[], held: ReadonlyMap<string, string>): { id: string; user: string }[] {
  return selection.flatMap((id) => (held.has(id) ? [{ id, user: held.get(id)! }] : []))
}

/** The start and the size of a box along `axis`, and the move that shifts an object by `by` along it. */
function along(axis: Axis) {
  const across = axis === 'across'
  return {
    start: (b: Frame) => (across ? b.x : b.y),
    size: (b: Frame) => (across ? b.w : b.h),
    shifted: (p: Placed, by: number): Move => ({ id: p.id, x: p.at.x + (across ? by : 0), y: p.at.y + (across ? 0 : by) }),
  }
}

/** Where a row laid out along an axis starts, and the gap after each of its objects but the last. */
interface RowPlan {
  first: number
  gaps: number[]
}

/** The plan of `row` laid out along `axis` in its order, as `distributeMoves` says. */
function rowPlan(row: readonly Placed[], axis: Axis, gap: number | null, to: AlignTo, anchor: string | null, area: Frame): RowPlan {
  const { start, size } = along(axis)
  const sizes = row.reduce((sum, p) => sum + size(p.box), 0)
  const gaps = row.slice(1).map(() => gap ?? 0)
  if (gap === null) {
    const from = isArea(to) ? start(area) : start(row[0]!.box)
    const until = isArea(to) ? start(area) + size(area) : start(row.at(-1)!.box) + size(row.at(-1)!.box)
    const room = until - from - sizes
    const each = Math.floor(room / gaps.length)
    const wider = room - each * gaps.length
    return { first: from, gaps: gaps.map((_, i) => each + (i < wider ? 1 : 0)) }
  }
  if (isArea(to)) return { first: start(area) + Math.floor((size(area) - sizes - gap * gaps.length) / 2), gaps }
  // the object that stays: the anchor, or the first; the first then lies as far before it as the row needs
  const stays = to === 'anchor' ? Math.max(0, row.findIndex((p) => p.id === anchor)) : 0
  return { first: start(row[stays]!.box) - row.slice(0, stays).reduce((sum, p) => sum + size(p.box) + gap, 0), gaps }
}

/** The moves that put `row` where `plan` says, one after the other; an object already there is left out. */
function laidOut(row: readonly Placed[], axis: Axis, plan: RowPlan): Move[] {
  const { start, size, shifted } = along(axis)
  let at = plan.first
  return row.flatMap((p, i) => {
    const by = at - start(p.box)
    at += size(p.box) + (plan.gaps[i] ?? 0)
    return by === 0 ? [] : [shifted(p, by)]
  })
}

/** The moves that dock the objects to the anchor along `axis` (D2506): those whose centre lies before the anchor's end at
 *  its near edge, the others start at its far edge, several on one side behind each other, the nearest first. */
export function dockMoves(placed: readonly Placed[], axis: Axis, anchor: string | null): Move[] {
  const fixed = placed.find((p) => p.id === anchor)
  if (!fixed) return []
  const { start, size, shifted } = along(axis)
  const centre = (b: Frame) => start(b) + size(b) / 2
  const others = placed.filter((p) => p !== fixed)
  const before = others.filter((p) => centre(p.box) < centre(fixed.box)).sort((p, q) => start(q.box) + size(q.box) - start(p.box) - size(p.box))
  const after = others.filter((p) => centre(p.box) >= centre(fixed.box)).sort((p, q) => start(p.box) - start(q.box))
  const moves = new Map<string, Move>()
  let limit = start(fixed.box)
  for (const p of before) {
    const by = limit - size(p.box) - start(p.box)
    if (by !== 0) moves.set(p.id, shifted(p, by))
    limit -= size(p.box)
  }
  limit = start(fixed.box) + size(fixed.box)
  for (const p of after) {
    const by = limit - start(p.box)
    if (by !== 0) moves.set(p.id, shifted(p, by))
    limit += size(p.box)
  }
  return placed.flatMap((p) => moves.get(p.id) ?? [])
}

/** The moves that swap two objects (D2508): each to the top-left corner of the other's box. None unless there are two. */
export function swapMoves(placed: readonly Placed[]): Move[] {
  if (placed.length !== 2) return []
  const [a, b] = placed as [Placed, Placed]
  const to = (p: Placed, q: Placed): Move => ({ id: p.id, x: p.at.x + q.box.x - p.box.x, y: p.at.y + q.box.y - p.box.y })
  return [to(a, b), to(b, a)]
}

/** How far *Fill* and *Stretch* take an object: up to the anchor's near edge, or to its far edge (D2507). */
export type Reach = 'fill' | 'stretch'

/** A selected object as fill and stretch see it: its own frame, the place its anchor holds, its turn and proportions. */
export interface Fitted extends Sized {
  at: Point
}

/** A new frame for an object, `x` and `y` the place for its anchor as `move_objects` takes it. */
export interface Reframe {
  id: string
  x: number
  y: number
  w: number
  h: number
}

/** The new frames that fill or stretch the objects up to the anchor along `axis` (D2507), the edge away from it kept.
 *  An object that keeps its proportions takes the new width or height, the other side following from its top or left
 *  edge; a turned object (but upside down) is left out, and so is one that would not change. */
export function reachFrames(fitted: readonly Fitted[], reach: Reach, axis: Axis, anchor: string | null): Reframe[] {
  const fixed = fitted.find((o) => o.id === anchor)
  if (!fixed) return []
  const across = axis === 'across'
  const target = outlineBox(fixed.frame, fixed.rotation)
  const [aFrom, aTo] = across ? [target.x, target.x + target.w] : [target.y, target.y + target.h]
  return fitted.flatMap((o) => {
    if (o === fixed || o.rotation % 180 !== 0) return []
    const f = o.frame
    let [from, to] = across ? [f.x, f.x + f.w] : [f.y, f.y + f.h]
    if (reach === 'stretch') [from, to] = [Math.min(from, aFrom), Math.max(to, aTo)]
    else if (to <= aFrom) to = aFrom
    else if (from >= aTo) from = aTo
    let frame = across ? { ...f, x: from, w: to - from } : { ...f, y: from, h: to - from }
    if (o.aspect) frame = across ? { ...frame, h: Math.max(1, Math.round(frame.w / o.aspect)) } : { ...frame, w: Math.max(1, Math.round(frame.h * o.aspect)) }
    if (frame.x === f.x && frame.y === f.y && frame.w === f.w && frame.h === f.h) return []
    return [{ id: o.id, x: o.at.x + frame.x - f.x, y: o.at.y + frame.y - f.y, w: frame.w, h: frame.h }]
  })
}

/** The ghosts of `frames`: the box around each changed object's outline. */
export function reachPreview(fitted: readonly Fitted[], frames: readonly Reframe[]): Preview {
  const ghosts = frames.map((r) => {
    const o = fitted.find((q) => q.id === r.id)!
    return { id: r.id, box: outlineBox({ x: o.frame.x + r.x - o.at.x, y: o.frame.y + r.y - o.at.y, w: r.w, h: r.h }, o.rotation) }
  })
  return { ghosts, line: null }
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
