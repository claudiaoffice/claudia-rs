// What others do in the text, in the places of the composes editor (D3134, E18.2): `window-marks.ts` finds the marks
// in drawn characters, this puts them into paragraphs and UTF-16 units, with the words each says.
import type { MarkedPreview, MarkedWords, OthersInText } from '../window-state'
import type { ParagraphPlaces } from './paragraph-places'
import type { HeldMark, MarkUser, WindowMarks } from './window-marks'
import { caretName, heldByWords, pendingWordsFor, selectedByWords } from './window-words'

/** The marks of `marks` over the paragraphs `places` knows; a mark that is in none of them is left out. */
export function editorMarks(marks: WindowMarks, places: ParagraphPlaces): OthersInText {
  const words = (kind: MarkedWords['kind'], spans: readonly HeldMark[], says: (by: MarkUser) => string) =>
    spans.flatMap(({ from, to, by }) => places.stretches(from, to).map((stretch) => ({ kind, ...stretch, color: by.color, says: says(by) })))
  return {
    words: [...words('held', marks.held, heldByWords), ...words('selected', marks.selections, selectedByWords), ...words('pending', marks.pending, pendingWordsFor)],
    carets: marks.carets.flatMap(({ key, at, by }) => {
      const place = places.placeAt(at)
      return place ? [{ key, ...place, color: by.color, name: caretName(by) }] : []
    }),
    previews: marks.previews.flatMap(({ key, at, replaced, text, caret, by }) => {
      const place = places.placeAt(at)
      if (!place) return []
      const over = places.stretches(at, at + replaced - 1).find((stretch) => stretch.paragraph === place.paragraph)
      const [start, end] = over ? [over.start, over.end] : [place.offset, place.offset]
      return [{ key, paragraph: place.paragraph, start, end, text, caret, color: by.color, says: heldByWords(by), name: caretName(by) }]
    }),
  }
}

/** Where a click `units` UTF-16 units into the text of a preview puts the caret: the nearer end of the words the
 *  preview replaces, as none of its own characters are in the text. */
export function clickedInPreview(preview: Pick<MarkedPreview, 'start' | 'end' | 'text'>, units: number): number {
  return units * 2 < preview.text.length ? preview.start : preview.end
}
