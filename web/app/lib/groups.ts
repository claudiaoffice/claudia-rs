// Object groups on a page (D1746): a group is an object whose members hang at it by a `group` anchor, their place in
// its upright frame. A page draws no group of its own: it draws the members, each where it lies on the page at the
// angle it has there, so that print, thumbnails and the presenter's view need to know nothing of groups. The server
// does the same sums (`claudia_core.object_groups`); these only draw.
import type { Anchor, VisualObject } from './objects'
import { paintingOrder } from './objects'

/** Where the members of a group are, and the order they lie in (the stacks, front first, by group). */
interface Objects<A extends Anchor> {
  objects: Readonly<Record<string, VisualObject<A | Anchor>>>
  order: Readonly<Record<string, readonly string[]>>
}

/** The outermost group an object is a member of, or the object itself: what a press on it selects (D1749). */
export function outermost(objects: Readonly<Record<string, VisualObject<Anchor>>>, id: string): string {
  let at = id
  for (let o = objects[at]; o?.anchor.kind === 'group'; o = objects[at]) at = o.anchor.holder
  return at
}

/** Does this object turn? A chart or a table does not; a group only when everything in it does (D1748). */
export function turns(state: Objects<Anchor>, id: string): boolean {
  const o = state.objects[id]
  if (!o) return false
  if (o.kind === 'chart' || o.kind === 'table') return false
  return o.kind !== 'group' || (state.order[id] ?? []).every((member) => turns(state, member))
}

/** The offset `(dx, dy)` from a centre, turned `degrees` clockwise about it (y grows downwards). */
function turned(dx: number, dy: number, degrees: number): { dx: number; dy: number } {
  const r = (degrees * Math.PI) / 180
  return { dx: dx * Math.cos(r) - dy * Math.sin(r), dy: dx * Math.sin(r) + dy * Math.cos(r) }
}

/** Where a member's corner and angle are in its group's holder, the group lying at `(gx, gy)` with size `gw` by `gh`,
 * turned `turn` degrees: its centre turns about the group's (`out_of_group` on the server). */
export function outOfGroup(
  member: { x: number; y: number; w: number; h: number },
  rotation: number,
  group: { x: number; y: number; w: number; h: number },
  turn: number,
): { x: number; y: number; rotation: number } {
  const { dx, dy } = turned(member.x + member.w / 2 - group.w / 2, member.y + member.h / 2 - group.h / 2, turn)
  const cx = group.x + group.w / 2 + dx
  const cy = group.y + group.h / 2 + dy
  return { x: Math.round(cx - member.w / 2), y: Math.round(cy - member.h / 2), rotation: (((rotation + turn) % 360) + 360) % 360 }
}

/** What is drawn on a holder, back to front, every group opened: each member as an object of the holder, its anchor
 * the holder's (a copy of the outermost group's, moved to the member's corner) and its angle the one it has there.
 * `turns` gives an angle to draw a group at instead of its own (a turn being tried). */
export function drawnObjects<A extends Anchor & { x: number; y: number }>(
  state: Objects<A>,
  holder: string,
  turns: Readonly<Record<string, number>> = {},
): VisualObject<A>[] {
  const out: VisualObject<A>[] = []
  for (const top of paintingOrder(state.order[holder], state.objects) as VisualObject<A>[]) {
    if (top.kind !== 'group') {
      out.push(top)
      continue
    }
    const draw = (o: VisualObject<Anchor>, x: number, y: number, rotation: number) => {
      if (o.kind !== 'group') {
        out.push({ ...o, anchor: { ...top.anchor, x, y }, rotation } as VisualObject<A>)
        return
      }
      const frame = { x, y, w: o.w, h: o.h }
      for (const member of paintingOrder(state.order[o.id], state.objects)) {
        if (member.anchor.kind !== 'group') continue
        const at = outOfGroup({ x: member.anchor.x, y: member.anchor.y, w: member.w, h: member.h }, member.rotation, frame, rotation)
        draw(member, at.x, at.y, at.rotation)
      }
    }
    draw(top, top.anchor.x, top.anchor.y, turns[top.id] ?? top.rotation)
  }
  return out
}

/** Where an object lies on the page: its corner, size and angle there, a member's worked out through its groups. */
export function pagePlace(state: Objects<Anchor>, id: string): { x: number; y: number; w: number; h: number; rotation: number } | null {
  const o = state.objects[id]
  if (!o) return null
  const a = o.anchor as Anchor & { x?: number; y?: number }
  if (a.kind !== 'group') return a.x === undefined || a.y === undefined ? null : { x: a.x, y: a.y, w: o.w, h: o.h, rotation: o.rotation }
  const group = pagePlace(state, a.holder)
  if (!group) return null
  const at = outOfGroup({ x: a.x, y: a.y, w: o.w, h: o.h }, o.rotation, group, group.rotation)
  return { x: at.x, y: at.y, w: o.w, h: o.h, rotation: at.rotation }
}

/** Where a member's corner and angle are in its group's plane, when its frame lies at `page` on the page at the angle
 * `rotation` there: the inverse of `outOfGroup`, for a move, a resize or a turn tried on the page. */
export function intoGroupPlane(
  state: Objects<Anchor>,
  id: string,
  page: { x: number; y: number; w: number; h: number },
  rotation: number,
): { x: number; y: number; rotation: number } | null {
  const o = state.objects[id]
  if (o?.anchor.kind !== 'group') return null
  const group = pagePlace(state, o.anchor.holder)
  if (!group) return null
  const { dx, dy } = turned(page.x + page.w / 2 - (group.x + group.w / 2), page.y + page.h / 2 - (group.y + group.h / 2), -group.rotation)
  const cx = group.w / 2 + dx
  const cy = group.h / 2 + dy
  return { x: Math.round(cx - page.w / 2), y: Math.round(cy - page.h / 2), rotation: (((rotation - group.rotation) % 360) + 360) % 360 }
}

/** The member of `group` that `id` is, or lies in at any depth; `null` when it is not in the group. */
export function childIn(objects: Readonly<Record<string, VisualObject<Anchor>>>, group: string, id: string): string | null {
  let at = id
  for (let o = objects[at]; o?.anchor.kind === 'group'; o = objects[at]) {
    if (o.anchor.holder === group) return at
    at = o.anchor.holder
  }
  return null
}
