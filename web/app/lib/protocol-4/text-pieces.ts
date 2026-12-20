// The pieces each drawn paragraph of a composes window is made of (Taiga #1055): stretches of text drawn alike, selected or not, and the
// caret, each with where it starts in drawn characters, so that a click can be turned back into a place. Others' marks
// (D3134) cut it further: held words, others' carets, and previews drawn in place of the words they replace. Kept apart
// from the component so it is tested.
import { isUnanswered, type DrawnId, type DrawnParagraph } from './drawn-text'
import { scalarsBeforeUnit } from './text-units'
import { sameMarkUser, type MarkUser, type PreviewMark, type WindowMarks } from './window-marks'

/** Text drawn alike, the caret (`caret`, with no text), or someone else's caret (`peer`, with no text). `at` counts
 *  drawn characters from the start of the text up to the piece, paragraph breaks included; except in a preview
 *  (`preview`), whose text is not drawn characters: it stands in place of those from `at` up to `preview.end`. */
export interface Piece {
  key: string
  at: number
  text: string
  selected: boolean
  caret: boolean
  /** Who holds these words, when someone does. */
  held?: MarkUser
  /** Whose selection these words are in, when someone else's. */
  selectedBy?: MarkUser
  /** Whose words these words of a pending step wait for, when they are such. */
  pending?: MarkUser
  /** Whose caret this is, when it is someone else's. */
  peer?: MarkUser
  /** Part of a preview, which replaces the drawn characters from `at` up to `end`. */
  preview?: PreviewPlace
}

/** Where a piece of a preview is: the drawn characters the preview replaces end at `end`; `before` UTF-16 units of the
 *  preview's text come before the piece, of `length` in all. */
export interface PreviewPlace {
  end: number
  before: number
  length: number
}

/** What a drawn piece carries for clicks, as its `data-*` attributes: where it starts and, in a preview, its place. */
export interface PieceData {
  at?: string
  atEnd?: string
  previewBefore?: string
  previewLength?: string
}

/** Where a click `units` UTF-16 units into the text of the piece that carries `data` puts the caret, in drawn
 *  characters from the start (D3123: the browser counts UTF-16, the text scalar values). */
export function clickedPlace(data: PieceData, text: string, units: number): number {
  const at = Number(data.at)
  if (data.atEnd === undefined) return at + scalarsBeforeUnit(text, units)
  return clickedInPreview(at, { end: Number(data.atEnd), before: Number(data.previewBefore), length: Number(data.previewLength) }, units)
}

/** Where a click `units` UTF-16 units into a piece of a preview puts the caret: the nearer end of the words the preview
 *  replaces, by where the click is in the whole preview (D3134). */
export function clickedInPreview(at: number, preview: PreviewPlace, units: number): number {
  return (preview.before + units) * 2 < preview.length ? at : preview.end
}

/** A paragraph as the component draws it: its pieces, where it ends, and whether it has no character. */
export interface ParagraphPieces {
  key: string
  end: number
  empty: boolean
  pieces: Piece[]
}

const NO_MARKS: WindowMarks = { held: [], previews: [], carets: [], selections: [], pending: [] }

/** The pieces of every paragraph, with the caret at `caretAt`, the selection from there to `markAt`, and `marks`. */
export function paragraphPieces(paragraphs: readonly DrawnParagraph[], caretAt: number, markAt: number, marks: WindowMarks = NO_MARKS): ParagraphPieces[] {
  const from = Math.min(caretAt, markAt)
  const to = Math.max(caretAt, markAt)
  let start = 0
  return paragraphs.map((paragraph) => {
    const first = start + 1 // right after the paragraph's break
    const end = first + paragraph.characters.length
    start = end
    const pieces: Piece[] = []
    const placesBefore = (at: number) => {
      for (const c of marks.carets) if (c.at === at) pieces.push({ key: `k${c.key}`, at, text: '', selected: false, caret: false, peer: c.by })
      if (at === caretAt) pieces.push(caretPiece(at))
    }
    for (let at = first; at <= end; at++) {
      const previews = marks.previews.filter((p) => p.at === at)
      placesBefore(at)
      if (previews.length > 0) {
        const skipped = Math.min(Math.max(...previews.map((p) => p.replaced)), end - at)
        if (caretAt > at && caretAt < at + skipped) pieces.push(caretPiece(at))
        for (const preview of previews) pieces.push(...previewPieces(preview))
        if (skipped > 0) {
          at += skipped - 1
          continue
        }
      }
      if (at === end) break
      const ch = paragraph.characters[at - first]!.ch
      const over = (spans: WindowMarks['held']) => spans.find((h) => h.from <= at && at <= h.to)?.by
      textInto(pieces, { at, ch, selected: at >= from && at < to, held: over(marks.held), selectedBy: over(marks.selections), pending: over(marks.pending) })
    }
    return { key: keyOf(paragraph.id), end, empty: paragraph.characters.length === 0, pieces }
  })
}

function caretPiece(at: number): Piece {
  return { key: 'c', at, text: '', selected: false, caret: true }
}

/** A drawn character, and how it is drawn. */
interface DrawnPlace {
  at: number
  ch: string
  selected: boolean
  held: MarkUser | undefined
  selectedBy: MarkUser | undefined
  pending: MarkUser | undefined
}

/** A drawn character joins the piece before it when it is drawn alike, else begins one. */
function textInto(pieces: Piece[], { at, ch, selected, held, selectedBy, pending }: DrawnPlace) {
  const last = pieces.at(-1)
  const alike = last && !last.caret && !last.peer && !last.preview && last.selected === selected
  if (alike && sameMarkUser(last.held, held) && sameMarkUser(last.selectedBy, selectedBy) && sameMarkUser(last.pending, pending)) {
    last.text += ch
    return
  }
  const marked = { ...(held ? { held } : {}), ...(selectedBy ? { selectedBy } : {}), ...(pending ? { pending } : {}) }
  pieces.push({ key: `t${at}`, at, text: ch, selected, caret: false, ...marked })
}

/** A preview: its text before its typist's caret, the caret, its text after; empty parts left out. */
function previewPieces(preview: PreviewMark): Piece[] {
  const before = preview.text.slice(0, preview.caret)
  const after = preview.text.slice(preview.caret)
  const piece = (part: string, text: string, mark: Pick<Piece, 'held' | 'peer'>): Piece => ({
    key: `p${preview.key}${part}`,
    at: preview.at,
    text,
    selected: false,
    caret: false,
    ...mark,
    preview: { end: preview.at + preview.replaced, before: part === '0' ? 0 : before.length, length: preview.text.length },
  })
  return [
    ...(before ? [piece('0', before, { held: preview.by })] : []),
    piece('k', '', { peer: preview.by }),
    ...(after ? [piece('1', after, { held: preview.by })] : []),
  ]
}

function keyOf(id: DrawnId): string {
  return isUnanswered(id) ? `edit ${id.edit} ${id.k}` : `${id[0]} ${id[1]}`
}
