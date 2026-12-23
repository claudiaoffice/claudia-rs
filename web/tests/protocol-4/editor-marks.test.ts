import { describe, expect, it } from 'vitest'
import type { CharId } from '~/lib/protocol-4.generated'
import { clickedInPreview, editorMarks } from '~/lib/protocol-4/editor-marks'
import { ParagraphPlaces } from '~/lib/protocol-4/paragraph-places'
import type { MarkUser, WindowMarks } from '~/lib/protocol-4/window-marks'

const a = (n: number): CharId => ['a', n]
const BEN: MarkUser = { kind: 'user', user: 'Ben', color: '#3cb44b' }
const OWN: MarkUser = { kind: 'own', color: '#e6194b' }
const NONE: WindowMarks = { held: [], previews: [], carets: [], selections: [], pending: [] }

/** The places of a text of `paragraphs`, and their keys. */
function drawn(...paragraphs: string[]) {
  const places = new ParagraphPlaces()
  let n = 0
  const text = places.draw(paragraphs.map((text) => ({ id: a(++n), characters: Array.from(text).map((ch) => ({ id: a(++n), ch })) })))
  return { places, keys: text.map((p) => p.key) }
}

describe('what others do, in the places of the editor (D3134)', () => {
  it('marks held words with their holder, in each paragraph they reach', () => {
    const { places, keys } = drawn('One', 'Two')
    // drawn characters: 0 break, 1-3 One, 4 break, 5-7 Two; held from "ne" to "Tw"
    expect(editorMarks({ ...NONE, held: [{ from: 2, to: 6, by: BEN }] }, places).words).toEqual([
      { kind: 'held', paragraph: keys[0], start: 1, end: 3, color: '#3cb44b', says: 'Held by Ben' },
      { kind: 'held', paragraph: keys[1], start: 0, end: 2, color: '#3cb44b', says: 'Held by Ben' },
    ])
  })

  it('counts an emoji as the two units the editor counts', () => {
    const { places } = drawn('a😀b')
    expect(editorMarks({ ...NONE, held: [{ from: 2, to: 2, by: BEN }] }, places).words).toMatchObject([{ start: 1, end: 3 }])
  })

  it('says of selected words and of words that wait whose they are', () => {
    const { places } = drawn('One')
    const { words } = editorMarks({ ...NONE, selections: [{ from: 1, to: 1, by: OWN }], pending: [{ from: 2, to: 3, by: BEN }] }, places)
    expect(words.map(({ kind, says }) => [kind, says])).toEqual([
      ['selected', 'Selected by her in another window'],
      ['pending', "Waiting for Ben's words"],
    ])
  })

  it('keeps two carets of one person apart, each with a name', () => {
    const { places, keys } = drawn('One')
    const carets = [
      { key: '7', at: 1, by: BEN },
      { key: '8', at: 4, by: OWN },
    ]
    expect(editorMarks({ ...NONE, carets }, places).carets).toEqual([
      { key: '7', paragraph: keys[0], offset: 0, color: '#3cb44b', name: 'Ben' },
      { key: '8', paragraph: keys[0], offset: 3, color: '#e6194b', name: 'You, in another window' },
    ])
  })

  it('puts a preview over the words it replaces, no further than its paragraph', () => {
    const { places, keys } = drawn('One', 'Two')
    const previews = [{ key: 'p', at: 2, replaced: 4, text: 'n', caret: 1, by: BEN }]
    expect(editorMarks({ ...NONE, previews }, places).previews).toEqual([
      { key: 'p', paragraph: keys[0], start: 1, end: 3, text: 'n', caret: 1, color: '#3cb44b', says: 'Held by Ben', name: 'Ben' },
    ])
  })
})

describe('a click into a preview', () => {
  it('goes to the nearer end of the words the preview replaces', () => {
    const preview = { start: 1, end: 3, text: 'abcd' }
    expect(clickedInPreview(preview, 1)).toBe(1)
    expect(clickedInPreview(preview, 2)).toBe(3)
  })
})
