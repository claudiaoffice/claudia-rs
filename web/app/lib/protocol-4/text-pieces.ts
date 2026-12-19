// The pieces each drawn paragraph of a composes window is made of (Taiga #1055): stretches of text drawn alike, selected or not, and the
// caret, each with where it starts in drawn characters, so that a click can be turned back into a place. Kept apart
// from the component so it is tested.
import { isUnanswered, type DrawnId, type DrawnParagraph } from './drawn-text'

/** Text drawn alike, or the caret (`caret`, with no text). `at` counts drawn characters from the start of the text up to
 *  the piece, paragraph breaks included. */
export interface Piece {
  key: string
  at: number
  text: string
  selected: boolean
  caret: boolean
}

/** A paragraph as the component draws it: its pieces, where it ends, and whether it has no character. */
export interface ParagraphPieces {
  key: string
  end: number
  empty: boolean
  pieces: Piece[]
}

/** The pieces of every paragraph, with the caret at `caretAt` and the selection from there to `markAt`. */
export function paragraphPieces(paragraphs: readonly DrawnParagraph[], caretAt: number, markAt: number): ParagraphPieces[] {
  const from = Math.min(caretAt, markAt)
  const to = Math.max(caretAt, markAt)
  let start = 0
  return paragraphs.map((paragraph) => {
    const first = start + 1 // right after the paragraph's break
    const end = first + paragraph.characters.length
    start = end
    const pieces: Piece[] = []
    paragraph.characters.forEach((c, k) => {
      const at = first + k
      if (at === caretAt) pieces.push({ key: 'c', at, text: '', selected: false, caret: true })
      const selected = at >= from && at < to
      const last = pieces.at(-1)
      if (last && !last.caret && last.selected === selected) last.text += c.ch
      else pieces.push({ key: `t${at}`, at, text: c.ch, selected, caret: false })
    })
    if (caretAt === end && caretAt >= first) pieces.push({ key: 'c', at: end, text: '', selected: false, caret: true })
    return { key: keyOf(paragraph.id), end, empty: paragraph.characters.length === 0, pieces }
  })
}

function keyOf(id: DrawnId): string {
  return isUnanswered(id) ? `edit ${id.edit} ${id.k}` : `${id[0]} ${id[1]}`
}
