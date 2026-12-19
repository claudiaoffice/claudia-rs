import { describe, expect, it } from 'vitest'
import type { CharId, TextParagraph } from '~/lib/protocol-4.generated'
import { anchorIndex, drawnCharacters, drawnParagraphs, Unplaceable, type UnansweredEdit } from '~/lib/protocol-4/drawn-text'
import { charactersOf, paragraphsOf } from '~/lib/protocol-4/window-text'

const A = 'a000000000000001'
const HI: TextParagraph[] = [{ id: [A, 1], style: 'body', chunks: [{ series: A, start: 2, text: 'Hi ', author: 'Ana', via: null }] }]
const windowCharacters = charactersOf(paragraphsOf(HI))
const a = (n: number): CharId => [A, n]

function edit(seq: number, change: Partial<UnansweredEdit>): UnansweredEdit {
  return { seq, after: a(4), remove: null, text: '', ...change }
}

function shown(edits: UnansweredEdit[]): string {
  return drawnCharacters(windowCharacters, edits)
    .map((c) => c.ch)
    .join('')
}

describe('what the window draws: its text with every edit not answered yet on top (D3120)', () => {
  it('draws typed characters at once, without ids', () => {
    const drawn = drawnCharacters(windowCharacters, [edit(1, { text: 'ok' })])
    expect(drawn.map((c) => c.ch).join('')).toBe(' Hi ok')
    expect(drawn[4]?.id).toEqual({ edit: 1, k: 0 })
  })

  it('applies the edits in order, a later one placed after a character an earlier one typed', () => {
    expect(shown([edit(1, { text: 'ok' }), edit(2, { after: { edit: 1, k: 1 }, text: '!' })])).toBe(' Hi ok!')
  })

  it('hides removed characters, its own and those it holds', () => {
    expect(shown([edit(1, { text: 'ok' }), edit(2, { after: a(2), remove: { from: a(3), to: { edit: 1, k: 0 } } })])).toBe(' Hk')
  })

  it('draws a new paragraph break as a new paragraph, and a removed one as joined paragraphs', () => {
    const split = drawnParagraphs(drawnCharacters(windowCharacters, [edit(1, { after: a(2), text: ' ' })]))
    expect(split.map((p) => p.characters.map((c) => c.ch).join(''))).toEqual(['H', 'i '])
    expect(split[1]?.id).toEqual({ edit: 1, k: 0 })
  })

  it('cannot place an edit whose place the window no longer holds', () => {
    expect(() => drawnCharacters(windowCharacters, [edit(1, { after: a(9), text: 'x' })])).toThrow(Unplaceable)
    expect(() => drawnCharacters(windowCharacters, [edit(1, { after: { edit: 7, k: 0 }, text: 'x' })])).toThrow(Unplaceable)
  })

  it('finds where an anchor stands: after its character, or before the first at the head', () => {
    const drawn = drawnCharacters(windowCharacters, [edit(1, { text: 'ok' })])
    expect(anchorIndex(drawn, null)).toBe(0)
    expect(anchorIndex(drawn, a(4))).toBe(4)
    expect(anchorIndex(drawn, { edit: 1, k: 1 })).toBe(6)
    expect(anchorIndex(drawn, a(99))).toBe(-1)
  })
})
