// The marks a composes window draws over its text (Taiga #1056, design skeleton §2.3): others' carets, the words they
// hold, and the preview of what they type there. The device names them by character ids; this turns them into places
// in the drawn text, counted as the text view counts its caret (drawn characters from the start, paragraph breaks
// included), so that the pieces the window draws need no ids. What the device sends, and how, is read elsewhere.
import type { CharId, CharRange, User } from '../protocol-4.generated'
import { isUnanswered, type DrawnCharacter, type DrawnParagraph } from './drawn-text'
import { scalarsOf } from './text-units'

/** Who a mark is of: a person (`user` null when their name is not known here), or this device's own other window
 *  ("you, in another window", D3120). */
export type MarkHolder = { kind: 'person'; user: User | null; color: string } | { kind: 'own'; color: string }

/** Words someone holds, by ids. */
export interface HeldSource {
  holder: MarkHolder
  char_range: CharRange
}

/** What someone types in the words they hold, by ids (D3133): `text` in place of `char_range`, right after `after`;
 *  `caret` counts scalar values of `text` (D3123). */
export interface PreviewSource {
  id: string
  holder: MarkHolder
  after: CharId | null
  char_range: CharRange | null
  text: string
  caret: number
}

/** Someone's caret, right after the character `after`; null: at the head of the text. */
export interface CaretSource {
  key: string
  holder: MarkHolder
  after: CharId | null
}

/** Everything the window marks, by ids. */
export interface MarkSources {
  held: HeldSource[]
  previews: PreviewSource[]
  carets: CaretSource[]
  /** Others' selections, by the words they hold: drawn as held words are, by drawn place. */
  selections: HeldSource[]
}

/** Held words, from the drawn character `from` to `to`, both included. */
export interface HeldMark {
  from: number
  to: number
  holder: MarkHolder
}

/** A preview: `text` drawn at `at` in place of the `replaced` drawn characters from there; `caret` counts UTF-16 units. */
export interface PreviewMark {
  key: string
  at: number
  replaced: number
  text: string
  caret: number
  holder: MarkHolder
}

/** Someone's caret, before the drawn character `at`. */
export interface CaretMark {
  key: string
  at: number
  holder: MarkHolder
}

/** The marks in drawn places; a mark whose characters the window does not draw is left out. */
export interface WindowMarks {
  held: HeldMark[]
  previews: PreviewMark[]
  carets: CaretMark[]
  /** Others' selections, as held words are placed. */
  selections: HeldMark[]
}

/** The marks of `sources` over the drawn paragraphs. */
export function windowMarks(paragraphs: readonly DrawnParagraph[], sources: MarkSources): WindowMarks {
  const drawn: DrawnCharacter[] = paragraphs.flatMap((p) => [{ id: p.id, ch: '' }, ...p.characters])
  const places = new Map<string, number>()
  drawn.forEach((c, k) => {
    if (!isUnanswered(c.id)) places.set(JSON.stringify(c.id), k)
  })
  const indexOf = (id: CharId) => places.get(JSON.stringify(id)) ?? -1
  const spans = (from: readonly HeldSource[]) =>
    from.flatMap(({ holder, char_range }) => {
      const span = spanOf(indexOf, char_range)
      return span ? [{ ...span, holder }] : []
    })
  const previews = sources.previews.flatMap((source) => {
    const mark = previewMark(indexOf, source)
    return mark ? [mark] : []
  })
  const carets = sources.carets.flatMap(({ key, holder, after }) => {
    const at = after === null ? 1 : indexOf(after) + 1 // the head of the text is the start of its first paragraph
    // A window typing in its held words is shown by its preview's caret (#1047): one on a real id there is not drawn.
    const typing = previews.some((p) => sameHolder(p.holder, holder) && p.at <= at && at <= p.at + p.replaced)
    return at > 0 && !typing ? [{ key, at, holder }] : []
  })
  return { held: spans(sources.held), previews, carets, selections: spans(sources.selections) }
}

/** Whether two marks are of the same holder. */
export function sameHolder(a: MarkHolder | undefined, b: MarkHolder | undefined): boolean {
  if (!a || !b) return a === b
  return a.kind === b.kind && (a.kind === 'own' || (b.kind === 'person' && a.user === b.user))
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
  return { key: source.id, at, replaced, text: source.text, caret, holder: source.holder }
}
