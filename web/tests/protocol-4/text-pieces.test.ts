import { describe, expect, it } from 'vitest'
import type { DrawnParagraph } from '~/lib/protocol-4/drawn-text'
import { clickedInPreview, paragraphPieces } from '~/lib/protocol-4/text-pieces'
import type { MarkUser, WindowMarks } from '~/lib/protocol-4/window-marks'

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

describe('the pieces of a paragraph with others\' marks', () => {
  /** "¶The quick": the break at 0, T at 1 … k at 9. */
  const TEXT: DrawnParagraph[] = [{ id: [A, 0], characters: [...'The quick'].map((ch, k) => ({ id: [A, 1 + k] as [string, number], ch })) }]
  const ANA: MarkUser = { kind: 'user', user: 'Ana', color: '#e6194b' }
  const OWN: MarkUser = { kind: 'own', color: '#3cb44b' }
  const NONE: WindowMarks = { held: [], previews: [], carets: [], selections: [], pending: [] }

  it('cuts the text where held words begin and end, saying who holds them', () => {
    const [p] = paragraphPieces(TEXT, 1, 1, { ...NONE, held: [{ from: 5, to: 9, by: ANA }] })
    expect(p?.pieces.map((piece) => [piece.text, piece.held ?? null])).toEqual([
      ['', null],
      ['The ', null],
      ['quick', ANA],
    ])
  })

  it('keeps held words of two users apart', () => {
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, held: [{ from: 1, to: 3, by: ANA }, { from: 4, to: 9, by: OWN }] })
    expect(p?.pieces.map((piece) => piece.text)).toEqual(['The', ' quick'])
  })

  it('draws others\' carets before their character, with who they are', () => {
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, carets: [{ key: 'Ana', at: 4, by: ANA }, { key: 'own', at: 10, by: OWN }] })
    expect(p?.pieces).toEqual([
      { key: 't1', at: 1, text: 'The', selected: false, caret: false },
      { key: 'kAna', at: 4, text: '', selected: false, caret: false, peer: ANA },
      { key: 't4', at: 4, text: ' quick', selected: false, caret: false },
      { key: 'kown', at: 10, text: '', selected: false, caret: false, peer: OWN },
    ])
  })

  it('draws a preview in place of the words it replaces, with its typist\'s caret inside', () => {
    const preview = { key: 'p', at: 5, replaced: 5, text: 'quick red', caret: 9, by: OWN }
    const [p] = paragraphPieces(TEXT, 10, 10, { ...NONE, held: [{ from: 5, to: 9, by: OWN }], previews: [preview], carets: [{ key: 'gone', at: 7, by: ANA }] })
    expect(p?.pieces).toEqual([
      { key: 't1', at: 1, text: 'The ', selected: false, caret: false },
      { key: 'pp0', at: 5, text: 'quick red', selected: false, caret: false, held: OWN, preview: { end: 10, before: 0, length: 9 } },
      { key: 'ppk', at: 5, text: '', selected: false, caret: false, peer: OWN, preview: { end: 10, before: 9, length: 9 } },
      { key: 'c', at: 10, text: '', selected: false, caret: true },
    ])
  })

  it('draws the window\'s own caret inside replaced words at the preview\'s start', () => {
    const preview = { key: 'p', at: 5, replaced: 5, text: 'red', caret: 0, by: ANA }
    const [p] = paragraphPieces(TEXT, 7, 7, { ...NONE, previews: [preview] })
    expect(p?.pieces.map((piece) => piece.key)).toEqual(['t1', 'c', 'ppk', 'pp1'])
  })

  it('draws a preview that replaces nothing where it goes, also at the end', () => {
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, previews: [{ key: 'p', at: 10, replaced: 0, text: '!', caret: 1, by: ANA }] })
    expect(p?.pieces.map((piece) => [piece.key, piece.text, piece.preview?.end])).toEqual([
      ['t1', 'The quick', undefined],
      ['pp0', '!', 10],
      ['ppk', '', 10],
    ])
  })

  it('cuts the text where someone else\'s selection begins and ends', () => {
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, selections: [{ from: 1, to: 3, by: ANA }] })
    expect(p?.pieces.map((piece) => [piece.text, piece.selectedBy ?? null])).toEqual([
      ['The', ANA],
      [' quick', null],
    ])
  })

  it('draws two previews at one place, one after the other', () => {
    const two = [
      { key: 'a', at: 10, replaced: 0, text: '!', caret: 1, by: ANA },
      { key: 'b', at: 10, replaced: 0, text: '?', caret: 1, by: OWN },
    ]
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, previews: two })
    expect(p?.pieces.filter((piece) => piece.text).map((piece) => piece.text)).toEqual(['The quick', '!', '?'])
  })

  it('takes a click in a preview to the nearer end of the words it replaces, over the whole preview', () => {
    const preview = { key: 'p', at: 5, replaced: 5, text: 'quick red', caret: 6, by: ANA }
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, previews: [preview] })
    const after = p!.pieces.find((piece) => piece.key === 'pp1')!
    expect(clickedInPreview(after.at, after.preview!, 0)).toBe(10) // right after the typist's caret: nearer the end
    const before = p!.pieces.find((piece) => piece.key === 'pp0')!
    expect(clickedInPreview(before.at, before.preview!, 2)).toBe(5)
  })

  it('cuts the text where a pending step\'s words begin and end', () => {
    const [p] = paragraphPieces(TEXT, 0, 0, { ...NONE, pending: [{ from: 5, to: 9, by: ANA }] })
    expect(p?.pieces.map((piece) => [piece.text, piece.pending ?? null])).toEqual([
      ['The ', null],
      ['quick', ANA],
    ])
  })
})
