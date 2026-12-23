// The places of the composes editor over the text view's (E18.2): the editor counts UTF-16 units in a paragraph it
// knows by a key, the text view counts drawn characters from the start of the text, paragraph breaks included (D3123).
// This is the only place that turns one into the other. A paragraph typed here has no id until its answer, then a
// provisional one, then the core's (D3120); its key stays the same through all three, so that the editor keeps the
// element it draws the paragraph in, and the browser its caret there.
import type { CharId, NamedEvent } from '../protocol-4.generated'
import type { DrawnId, DrawnParagraph } from './drawn-text'
import { renamedAnchor, withAnswered } from './edit-places'
import { scalarsBeforeUnit, scalarsOf } from './text-units'

/** A place in the editor: `offset` UTF-16 units into the paragraph it knows as `paragraph`. */
export interface EditorPlace {
  paragraph: string
  offset: number
}

/** A stretch of one paragraph, in UTF-16 units. */
export interface Stretch {
  paragraph: string
  start: number
  end: number
}

/** A paragraph as the editor draws it. */
export interface PlacedParagraph {
  key: string
  text: string
}

/** A paragraph that is drawn: its break's id now, its key, and how many drawn characters come before its text. */
interface Known extends PlacedParagraph {
  id: DrawnId
  first: number
}

export class ParagraphPlaces {
  private known: Known[] = []
  private keysGiven = 0

  /** The paragraphs the text view draws now, each with its key: the one it had, or a new one. */
  draw(paragraphs: readonly DrawnParagraph[]): PlacedParagraph[] {
    const before = new Map(this.known.map((p) => [nameOf(p.id), p.key]))
    let first = 0
    this.known = paragraphs.map(({ id, characters }) => {
      first += 1 // its break
      const paragraph = { id, key: before.get(nameOf(id)) ?? this.newKey(), text: characters.map((c) => c.ch).join(''), first }
      first += characters.length
      return paragraph
    })
    return this.known.map(({ key, text }) => ({ key, text }))
  }

  /** The edit `seq` was answered: the characters it typed have `ids` now. */
  answered(seq: number, ids: readonly CharId[]): void {
    this.rename((id) => withAnswered(id, seq, ids))
  }

  /** The core gave a series of provisional ids their names. */
  named(named: NamedEvent): void {
    this.rename((id) => renamedAnchor(id, named))
  }

  /** How many drawn characters come before `place`, as the text view counts its caret; null when its paragraph is not
   *  drawn. A place past the end of the paragraph is its end. */
  charactersBefore(place: EditorPlace): number | null {
    const paragraph = this.known.find((p) => p.key === place.paragraph)
    return paragraph ? paragraph.first + scalarsBeforeUnit(paragraph.text, place.offset) : null
  }

  /** The place `at` drawn characters from the start; null in a text with no paragraph. */
  placeAt(at: number): EditorPlace | null {
    const paragraph = this.known.findLast((p) => p.first <= at) ?? this.known[0]
    if (!paragraph) return null
    const before = scalarsOf(paragraph.text).slice(0, Math.max(0, at - paragraph.first))
    return { paragraph: paragraph.key, offset: before.join('').length }
  }

  /** The drawn characters `from` to `to`, both included, as stretches of the paragraphs they are in; breaks have none. */
  stretches(from: number, to: number): Stretch[] {
    return this.known.flatMap((p) => {
      if (to < p.first || from > p.first + p.text.length) return [] // no stretch of it, seen without counting its text
      const scalars = scalarsOf(p.text)
      const first = Math.max(0, from - p.first)
      const end = Math.min(scalars.length, to + 1 - p.first)
      if (first >= end) return []
      const units = (count: number) => scalars.slice(0, count).join('').length
      return [{ paragraph: p.key, start: units(first), end: units(end) }]
    })
  }

  private rename(name: (id: DrawnId) => DrawnId | null) {
    this.known = this.known.map((p) => ({ ...p, id: name(p.id) ?? p.id }))
  }

  private newKey(): string {
    return `p${++this.keysGiven}`
  }
}

function nameOf(id: DrawnId): string {
  return JSON.stringify(id)
}
