import { describe, expect, it } from 'vitest'
import type { CharId } from '~/lib/protocol-4.generated'
import type { DrawnId, DrawnParagraph } from '~/lib/protocol-4/drawn-text'
import { ParagraphPlaces } from '~/lib/protocol-4/paragraph-places'

const a = (n: number): CharId => ['a000000000000001', n]

/** A drawn paragraph whose break is `id`, with `text`; the ids of its characters do not matter here. */
function paragraph(id: DrawnId, text: string): DrawnParagraph {
  return { id, characters: Array.from(text).map((ch, k) => ({ id: a(100 + k), ch })) }
}

describe('the paragraphs and places of the editor, over the text view’s characters', () => {
  it('gives each paragraph its text and a key of its own', () => {
    const places = new ParagraphPlaces()
    const drawn = places.draw([paragraph(a(1), 'One'), paragraph(a(5), '')])
    expect(drawn.map((p) => p.text)).toEqual(['One', ''])
    expect(new Set(drawn.map((p) => p.key)).size).toBe(2)
  })

  it('turns a place in a paragraph into drawn characters from the start and back, breaks counted', () => {
    const places = new ParagraphPlaces()
    const [one, two] = places.draw([paragraph(a(1), 'One'), paragraph(a(5), 'Two')])
    expect(places.charactersBefore({ paragraph: one!.key, offset: 0 })).toBe(1)
    expect(places.charactersBefore({ paragraph: one!.key, offset: 3 })).toBe(4)
    expect(places.charactersBefore({ paragraph: two!.key, offset: 1 })).toBe(6)
    expect(places.placeAt(4)).toEqual({ paragraph: one!.key, offset: 3 })
    expect(places.placeAt(5)).toEqual({ paragraph: two!.key, offset: 0 })
    expect(places.placeAt(8)).toEqual({ paragraph: two!.key, offset: 3 })
  })

  it('counts the editor’s places in UTF-16 units and the text view’s in scalar values', () => {
    const places = new ParagraphPlaces()
    const [one] = places.draw([paragraph(a(1), 'a😀b')])
    expect(places.charactersBefore({ paragraph: one!.key, offset: 3 })).toBe(3) // after the emoji, two units long
    expect(places.placeAt(3)).toEqual({ paragraph: one!.key, offset: 3 })
    expect(places.placeAt(4)).toEqual({ paragraph: one!.key, offset: 4 })
  })

  it('keeps a place past the end of its paragraph at that end', () => {
    const places = new ParagraphPlaces()
    const [one] = places.draw([paragraph(a(1), 'One'), paragraph(a(5), 'Two')])
    expect(places.charactersBefore({ paragraph: one!.key, offset: 99 })).toBe(4)
  })

  it('knows no place in a paragraph that is not drawn, and none in a text with no paragraph', () => {
    const places = new ParagraphPlaces()
    expect(places.placeAt(0)).toBeNull()
    const [one] = places.draw([paragraph(a(1), 'One')])
    places.draw([paragraph(a(5), 'Two')])
    expect(places.charactersBefore({ paragraph: one!.key, offset: 0 })).toBeNull()
  })

  it('[must not break: E18.2] keeps the key of a new paragraph when its edit is answered and when the core names it', () => {
    const places = new ParagraphPlaces()
    const [first, typed] = places.draw([paragraph(a(1), 'One'), paragraph({ edit: 7, k: 0 }, '')])
    places.answered(7, [['~1', 1]])
    const answered = places.draw([paragraph(a(1), 'One'), paragraph(['~1', 1], 'T')])
    expect(answered.map((p) => p.key)).toEqual([first!.key, typed!.key])
    places.named({ series: '~1', ids: [{ from: 1, to: a(5), count: 1 }] })
    const named = places.draw([paragraph(a(1), 'One'), paragraph(a(5), 'Two')])
    expect(named.map((p) => p.key)).toEqual([first!.key, typed!.key])
  })

  it('keeps a paragraph’s key when another is put before it', () => {
    const places = new ParagraphPlaces()
    const [one] = places.draw([paragraph(a(1), 'One')])
    const after = places.draw([paragraph(a(5), 'Zero'), paragraph(a(1), 'One')])
    expect(after[1]!.key).toBe(one!.key)
    expect(after[0]!.key).not.toBe(one!.key)
  })
})
