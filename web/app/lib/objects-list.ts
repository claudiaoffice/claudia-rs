// The Objects here list (E10.33, D1742, D1744): what lies at a spot, front first, a group counted once, and what a
// row dragged to another place does to its stack. The server does the same sums (`ObjectModel.reorder_command`);
// these show the list and the slide while a row is dragged, before anything is sent.
import type { Anchor, VisualObject } from './objects'
import { childIn, outermost } from './groups'

/** The objects and their stacks, front first, by holder (a slide, or a group for its members). */
interface Stacks {
  objects: Readonly<Record<string, VisualObject<Anchor>>>
  order: Readonly<Record<string, readonly string[]>>
}

/** One row of the list: an object of the stack `stack`, `depth` groups deep from the list's own stack. */
export interface ListRow {
  id: string
  stack: string
  depth: number
  group: boolean
}

/** The objects of the stack `stack` (a slide, or the group one is inside) that lie where `drawn` were found under the
 * pointer, front first: a member counts as its group of that stack, and anything outside it is not counted. */
export function rowsHere(state: Stacks, stack: string, drawn: readonly string[]): string[] {
  const inside = state.objects[stack]?.kind === 'group'
  const found = new Set<string>()
  for (const id of drawn) {
    const own = inside ? childIn(state.objects, stack, id) : outermost(state.objects, id)
    if (own && state.objects[own]) found.add(own)
  }
  return (state.order[stack] ?? []).filter((id) => found.has(id))
}

/** The rows for `ids` of `stack`, in that order; an `opened` group is followed by its members, a level deeper. */
export function listRows(state: Stacks, stack: string, ids: readonly string[], opened: ReadonlySet<string>, depth = 0): ListRow[] {
  const rows: ListRow[] = []
  for (const id of ids) {
    const group = state.objects[id]?.kind === 'group'
    rows.push({ id, stack, depth, group })
    if (group && opened.has(id)) rows.push(...listRows(state, id, state.order[id] ?? [], opened, depth + 1))
  }
  return rows
}

/** `rows` with `id` taken out and put in before the row that was at `before` (`rows.length`: at the end). */
export function movedRow(rows: readonly string[], id: string, before: number): string[] {
  const at = rows.indexOf(id)
  if (at < 0) return [...rows]
  const out = rows.filter((x) => x !== id)
  out.splice(before > at ? before - 1 : before, 0, id)
  return out
}

/** The whole stack once `rows` of it are in this order: they take the places they have among themselves, so an
 * object not listed keeps its place, and so does one in `fixed` (held by a colleague); the others fill the places
 * left in the order given. */
export function reordered(stack: readonly string[], rows: readonly string[], fixed: readonly string[] = []): string[] {
  const places = rows.map((id) => stack.indexOf(id)).filter((p) => p >= 0).sort((a, b) => a - b)
  const free = rows.filter((id) => !fixed.includes(id))
  const out = [...stack]
  for (const place of places) if (!fixed.includes(stack[place]!)) out[place] = free.shift()!
  return out
}

/** Where `id` lies in its stack, counted from the front from 1, and how many lie there. */
export function placeIn(stack: readonly string[], id: string): { place: number; of: number } {
  return { place: stack.indexOf(id) + 1, of: stack.length }
}

/** What the status line says of the selected object's place (0 is the front): "2 of 4 from the front"; `''` for none. */
export function placeSaid(t: (msgid: string, vars?: Record<string, string | number>) => string, at: { place: number; of: number } | null): string {
  return at ? t('{place} of {of} from the front', { place: at.place + 1, of: at.of }) : ''
}
