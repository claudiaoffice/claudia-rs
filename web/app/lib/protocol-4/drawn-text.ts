// What a composes window draws (D3120, Taiga #1055): the text it holds with every edit not answered yet applied on top,
// in order. A character such an edit typed has no id until its answer: the window names it by its edit and its place
// in that edit's text (an unanswered character), never by an id it guesses (D3120's first condition).
import type { CharId } from '../protocol-4.generated'
import { PARAGRAPH_BREAK, sameId, type WindowCharacter } from './window-text'
import { scalarsOf } from './text-units'

/** The k-th character (in scalar values) that the unanswered edit `edit` types: no id yet. */
export interface UnansweredCharacter {
  edit: number
  k: number
}

/** A character as the window draws it: by its id, or, typed in an edit not answered yet, as an unanswered character. */
export type DrawnId = CharId | UnansweredCharacter

/** A place in the drawn text: right after a character, or the head of the text (`null`), as text anchors are (D3123). */
export type WindowAnchor = DrawnId | null

/** An edit drawn but not answered yet: protocol 4's `replace_text` with places that may be unanswered characters of the
 *  edits before it. `seq` numbers the window's edits, in the order made. */
export interface UnansweredEdit {
  seq: number
  after: WindowAnchor
  remove: { from: DrawnId; to: DrawnId } | null
  text: string
}

/** One character the window draws. */
export interface DrawnCharacter {
  id: DrawnId
  ch: string
}

/** A paragraph the window draws: its break's id and its characters after the break. */
export interface DrawnParagraph {
  id: DrawnId
  characters: DrawnCharacter[]
}

/** An edit names a place the drawn text does not have: what it was typed at went meanwhile. The window takes it back. */
export class Unplaceable extends Error {
  constructor(readonly seq: number) {
    super(`edit ${seq} has lost its place`)
  }
}

/** Whether `id` is an unanswered character, not an id. */
export function isUnanswered(id: DrawnId): id is UnansweredCharacter {
  return !Array.isArray(id)
}

/** Whether two drawn ids name the same character. */
export function sameDrawnId(a: WindowAnchor, b: WindowAnchor): boolean {
  if (a === null || b === null) return a === b
  if (isUnanswered(a) || isUnanswered(b)) return isUnanswered(a) && isUnanswered(b) && a.edit === b.edit && a.k === b.k
  return sameId(a, b)
}

/** The drawn text: `windowCharacters` with `edits` applied in order. An edit whose place is not there is `Unplaceable`. */
export function drawnCharacters(windowCharacters: readonly WindowCharacter[], edits: readonly UnansweredEdit[]): DrawnCharacter[] {
  const drawn: DrawnCharacter[] = windowCharacters.map((c) => ({ id: c.id, ch: c.ch }))
  if (edits.length < 2) return edits.reduce(withEdit, drawn)
  // Many edits wait after a paste: linked and found by id, each costs what it changes and not the length of the text.
  const text = new LinkedText(drawn)
  for (const edit of edits) text.apply(edit)
  return text.characters()
}

/** The index in `drawn` of the place right after `anchor`: 0 for the head, -1 when it is not drawn. */
export function anchorIndex(drawn: readonly DrawnCharacter[], anchor: WindowAnchor): number {
  if (anchor === null) return 0
  const at = drawn.findIndex((c) => sameDrawnId(c.id, anchor))
  return at < 0 ? -1 : at + 1
}

/** The drawn characters as paragraphs: each break begins one. */
export function drawnParagraphs(drawn: readonly DrawnCharacter[]): DrawnParagraph[] {
  const paragraphs: DrawnParagraph[] = []
  for (const c of drawn) {
    if (c.ch === PARAGRAPH_BREAK) paragraphs.push({ id: c.id, characters: [] })
    else paragraphs.at(-1)?.characters.push(c)
  }
  return paragraphs
}

/** `drawn` with `edit` applied. */
export function withEdit(drawn: DrawnCharacter[], edit: UnansweredEdit): DrawnCharacter[] {
  let kept = drawn
  if (edit.remove) {
    const from = placed(drawn, edit.remove.from, edit.seq)
    const to = placed(drawn, edit.remove.to, edit.seq)
    if (to < from) throw new Unplaceable(edit.seq)
    kept = [...drawn.slice(0, from - 1), ...drawn.slice(to)]
  }
  const at = edit.after === null ? 0 : placed(kept, edit.after, edit.seq)
  const typed = scalarsOf(edit.text).map((ch, k) => ({ id: { edit: edit.seq, k }, ch }))
  return [...kept.slice(0, at), ...typed, ...kept.slice(at)]
}

/** The index right after `id` in `drawn`, or `Unplaceable` for the edit `seq`. */
function placed(drawn: readonly DrawnCharacter[], id: DrawnId, seq: number): number {
  const at = anchorIndex(drawn, id)
  if (at < 0) throw new Unplaceable(seq)
  return at
}

/** A character with the ones around it that are still drawn. */
interface Link {
  c: DrawnCharacter
  before: Link | null
  next: Link | null
  gone: boolean
}

/** A drawn text that edits are applied to one after the other, each character found by its id. */
class LinkedText {
  private head: Link | null = null
  private byId = new Map<string | number, Map<number, Link>>()

  constructor(drawn: readonly DrawnCharacter[]) {
    this.insert(null, drawn)
  }

  apply(edit: UnansweredEdit): void {
    if (edit.remove) this.remove(edit.seq, edit.remove.from, edit.remove.to)
    const after = edit.after === null ? null : this.find(edit.after, edit.seq)
    this.insert(after, scalarsOf(edit.text).map((ch, k) => ({ id: { edit: edit.seq, k }, ch })))
  }

  characters(): DrawnCharacter[] {
    const all: DrawnCharacter[] = []
    for (let link = this.head; link; link = link.next) all.push(link.c)
    return all
  }

  private insert(after: Link | null, characters: readonly DrawnCharacter[]) {
    const next = after ? after.next : this.head
    let last = after
    for (const c of characters) {
      const link: Link = { c, before: last, next: null, gone: false }
      if (last) last.next = link
      else this.head = link
      this.remember(link)
      last = link
    }
    if (last) last.next = next
    if (next) next.before = last
  }

  private remove(seq: number, from: DrawnId, to: DrawnId) {
    const first = this.find(from, seq)
    const last = this.find(to, seq)
    const removed: Link[] = []
    for (let link: Link | null = first; link; link = link === last ? null : link.next) removed.push(link)
    if (removed.at(-1) !== last) throw new Unplaceable(seq) // `to` comes before `from`
    for (const link of removed) link.gone = true
    if (first.before) first.before.next = last.next
    else this.head = last.next
    if (last.next) last.next.before = first.before
  }

  private remember(link: Link) {
    const [series, n] = placeOfId(link.c.id)
    const ofSeries = this.byId.get(series) ?? new Map<number, Link>()
    this.byId.set(series, ofSeries.set(n, link))
  }

  private find(id: DrawnId, seq: number): Link {
    const [series, n] = placeOfId(id)
    const link = this.byId.get(series)?.get(n)
    if (!link || link.gone) throw new Unplaceable(seq)
    return link
  }
}

/** The two parts of a drawn id; an edit's number is never a series, which is text. */
function placeOfId(id: DrawnId): [string | number, number] {
  return isUnanswered(id) ? [id.edit, id.k] : [id[0], id[1]]
}
