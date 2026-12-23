// The marks a composes window draws over its text (D3134, design skeleton §2.3): others' carets, the words they
// hold, and the preview of what they type there. The device names them by character ids; this turns them into places
// in the drawn text, counted as the text view counts its caret (drawn characters from the start, paragraph breaks
// included), so that the pieces the window draws need no ids. What the device sends, and how, is read elsewhere.
import type { CharId, CharRange, User } from '../protocol-4.generated'
import { isUnanswered, type DrawnId, type DrawnParagraph } from './drawn-text'
import { scalarsOf } from './text-units'

/** Who a mark is of (a mark user): a user (`user` null when their name is not known here), or this device's own other window
 *  ("you, in another window", D3120). */
export type MarkUser = { kind: 'user'; user: User | null; color: string } | { kind: 'own'; color: string }

/** Words someone holds, by ids. */
export interface HeldSource {
  by: MarkUser
  char_range: CharRange
}

/** What someone types in the words they hold, by ids (D3133): `text` in place of `char_range`, right after `after`;
 *  `caret` counts scalar values of `text` (D3123). */
export interface PreviewSource {
  id: string
  by: MarkUser
  after: CharId | null
  char_range: CharRange | null
  text: string
  caret: number
}

/** Someone's caret, right after the character `after`; null: at the head of the text. */
export interface CaretSource {
  key: string
  by: MarkUser
  after: CharId | null
}

/** Everything the window marks, by ids. */
export interface MarkSources {
  held: HeldSource[]
  previews: PreviewSource[]
  carets: CaretSource[]
  /** Others' selections, placed as held words are. */
  selections: HeldSource[]
  /** The words of this window's pending steps, each `by` the user whose words it waits for. */
  pending: HeldSource[]
}

/** Held words, from the drawn character `from` to `to`, both included. */
export interface HeldMark {
  from: number
  to: number
  by: MarkUser
}

/** A preview: `text` drawn at `at` in place of the `replaced` drawn characters from there; `caret` counts UTF-16 units. */
export interface PreviewMark {
  key: string
  at: number
  replaced: number
  text: string
  caret: number
  by: MarkUser
}

/** Someone's caret, before the drawn character `at`. */
export interface CaretMark {
  key: string
  at: number
  by: MarkUser
}

/** The marks in drawn places; a mark whose characters the window does not draw is left out. */
export interface WindowMarks {
  held: HeldMark[]
  previews: PreviewMark[]
  carets: CaretMark[]
  /** Others' selections, as held words are placed. */
  selections: HeldMark[]
  /** The words of this window's pending steps, as held words are placed. */
  pending: HeldMark[]
}

/** The marks of `sources` over the drawn paragraphs. */
export function windowMarks(paragraphs: readonly DrawnParagraph[], sources: MarkSources): WindowMarks {
  const places = placesOf(paragraphs, idsIn(sources))
  const indexOf = (id: CharId) => places.get(id[0])?.get(id[1]) ?? -1
  const spans = (from: readonly HeldSource[]) =>
    from.flatMap(({ by, char_range }) => {
      const span = spanOf(indexOf, char_range)
      return span ? [{ ...span, by }] : []
    })
  const previews = sources.previews.flatMap((source) => {
    const mark = previewMark(indexOf, source)
    return mark ? [mark] : []
  })
  const carets = sources.carets.flatMap(({ key, by, after }) => {
    const at = after === null ? 1 : indexOf(after) + 1 // the head of the text is the start of its first paragraph
    // A window typing in its held words is shown by its preview's caret (D3107): one on a real id there is not drawn.
    const typing = previews.some((p) => sameMarkUser(p.by, by) && p.at <= at && at <= p.at + p.replaced)
    return at > 0 && !typing ? [{ key, at, by }] : []
  })
  return { held: spans(sources.held), previews, carets, selections: spans(sources.selections), pending: spans(sources.pending) }
}

/** Every character id the sources name. */
function idsIn({ held, previews, carets, selections, pending }: MarkSources): CharId[] {
  const ranges = [...held, ...previews, ...selections, ...pending].flatMap(({ char_range }) => (char_range ? [char_range.from, char_range.to] : []))
  return [...ranges, ...[...previews, ...carets].flatMap(({ after }) => (after ? [after] : []))]
}

/** Where each of `ids` is drawn, by series and number; -1 for one that is not. Only these are looked for, as the marks
 *  are few and the text may be long. */
function placesOf(paragraphs: readonly DrawnParagraph[], ids: readonly CharId[]): Map<string, Map<number, number>> {
  const places = new Map<string, Map<number, number>>()
  for (const [series, n] of ids) places.set(series, (places.get(series) ?? new Map<number, number>()).set(n, -1))
  if (!ids.length) return places
  let at = 0
  const look = (id: DrawnId) => {
    if (!isUnanswered(id)) {
      const ofSeries = places.get(id[0])
      if (ofSeries?.has(id[1])) ofSeries.set(id[1], at)
    }
    at++
  }
  for (const { id, characters } of paragraphs) {
    look(id)
    for (const c of characters) look(c.id)
  }
  return places
}

/** Whether two marks are of the same user, or both of the own other window. */
export function sameMarkUser(a: MarkUser | undefined, b: MarkUser | undefined): boolean {
  if (!a || !b) return a === b
  return a.kind === b.kind && (a.kind === 'own' || (b.kind === 'user' && a.user === b.user))
}

function spanOf(indexOf: (id: CharId) => number, range: CharRange): { from: number; to: number } | null {
  const from = indexOf(range.from)
  const to = indexOf(range.to)
  return from < 0 || to < from ? null : { from, to }
}

function previewMark(indexOf: (id: CharId) => number, source: PreviewSource): PreviewMark | null {
  let at: number
  let replaced = 0
  if (source.char_range) {
    const span = spanOf(indexOf, source.char_range)
    if (!span) return null
    at = span.from
    replaced = span.to - span.from + 1
  } else {
    const after = source.after === null ? 0 : indexOf(source.after) + 1
    if (after < 1 && source.after !== null) return null
    at = Math.max(1, after) // the head of the text is the start of its first paragraph
  }
  const caret = scalarsOf(source.text).slice(0, source.caret).join('').length
  return { key: source.id, at, replaced, text: source.text, caret, by: source.by }
}
