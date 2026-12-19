import { describe, expect, it } from 'vitest'
import type { DrawnParagraph } from '~/lib/protocol-4/drawn-text'
import { paragraphPieces } from '~/lib/protocol-4/text-pieces'

const A = 'a000000000000001'
/** "¶Hi" and "¶" (empty), as drawn: the break at 0, H at 1, i at 2, the second break at 3. */
const DRAWN: DrawnParagraph[] = [
  {
    id: [A, 1],
    characters: [
      { id: [A, 2], ch: 'H' },
      { id: { edit: 1, k: 0 }, ch: 'i' },
    ],
  },
  { id: [A, 9], characters: [] },
]

describe('the pieces a paragraph is drawn in', () => {
  it('puts the caret where it is, and says where each piece starts and each paragraph ends', () => {
    const [first, second] = paragraphPieces(DRAWN, 2, 2)
    expect(first?.pieces).toEqual([
      { key: 't1', at: 1, text: 'H', selected: false, caret: false },
      { key: 'c', at: 2, text: '', selected: false, caret: true },
      { key: 't2', at: 2, text: 'i', selected: false, caret: false },
    ])
    expect(first?.end).toBe(3)
    expect(second).toMatchObject({ end: 4, empty: true, pieces: [] })
  })

  it('marks the selection, across paragraphs, and draws the caret at its end', () => {
    const [first, second] = paragraphPieces(DRAWN, 4, 2)
    expect(first?.pieces.map((p) => [p.text, p.selected])).toEqual([
      ['H', false],
      ['i', true],
    ])
    expect(second?.pieces.map((p) => p.caret)).toEqual([true])
  })

  it('gives every paragraph its own key, whether its break has an id or not', () => {
    const keys = paragraphPieces([...DRAWN, { id: { edit: 2, k: 0 }, characters: [] }], 1, 1).map((p) => p.key)
    expect(new Set(keys).size).toBe(3)
  })
})
