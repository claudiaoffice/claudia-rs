import { describe, expect, it } from 'vitest'
import type { CharId, TextParagraph } from '~/lib/protocol-4.generated'
import { drawnCharacters, type DrawnCharacter, type UnansweredEdit, type WindowAnchor } from '~/lib/protocol-4/drawn-text'
import { backspace, caretStep, deleteForward, enter, mergedInto, touchesLock, typing } from '~/lib/protocol-4/text-edits'
import { charactersOf, paragraphsOf } from '~/lib/protocol-4/window-text'

const A = 'a000000000000001'
const B = 'b000000000000002'
const a = (n: number): CharId => [A, n]
const b = (n: number): CharId => [B, n]
/** "¶Hello" (A1, A2–A6) and "¶world" (B1, B2–B6). */
const TWO: TextParagraph[] = [
  { id: a(1), style: 'body', chunks: [{ series: A, start: 2, text: 'Hello', author: 'Ana', via: null }] },
  { id: b(1), style: 'body', chunks: [{ series: B, start: 2, text: 'world', author: 'Ana', via: null }] },
]
const drawn: DrawnCharacter[] = drawnCharacters(charactersOf(paragraphsOf(TWO)), [])
const at = (caret: WindowAnchor, mark: WindowAnchor = caret) => ({ caret, mark })

describe('what a key does, as an edit not answered yet (D3120, D3121)', () => {
  it('types after the caret, and the caret follows the last character typed', () => {
    expect(typing(drawn, at(a(6)), 1, 'ab')).toEqual({ edit: { seq: 1, after: a(6), remove: null, text: 'ab' }, caret: { edit: 1, k: 1 }, look: false })
  })

  it('types over a selection across a paragraph break in one edit', () => {
    const made = typing(drawn, at(b(4), a(3)), 1, 'and')
    expect(made.edit).toEqual({ seq: 1, after: a(3), remove: { from: a(4), to: b(4) }, text: 'and' })
  })

  it('Backspace removes the character before the caret, and at a paragraph’s start its break', () => {
    expect(backspace(drawn, at(a(6)), 1)?.edit).toEqual({ seq: 1, after: a(5), remove: { from: a(6), to: a(6) }, text: '' })
    expect(backspace(drawn, at(b(1)), 1)).toEqual({ edit: { seq: 1, after: a(6), remove: { from: b(1), to: b(1) }, text: '' }, caret: a(6), look: false })
  })

  it('Backspace at the start of the first paragraph does nothing (D3073)', () => {
    expect(backspace(drawn, at(a(1)), 1)).toBeNull()
  })

  it('Delete removes the character after the caret, at a paragraph’s end the next break, and nothing at the end', () => {
    expect(deleteForward(drawn, at(a(6)), 1)).toEqual({ edit: { seq: 1, after: a(6), remove: { from: b(1), to: b(1) }, text: '' }, caret: a(6), look: false })
    expect(deleteForward(drawn, at(b(6)), 1)).toBeNull()
  })

  it('Enter puts a break after the caret, and the caret after the break', () => {
    expect(enter(drawn, at(a(3)), 1)).toEqual({ edit: { seq: 1, after: a(3), remove: null, text: ' ' }, caret: { edit: 1, k: 0 }, look: false })
  })

  it('Enter at a paragraph’s start puts the break before its break, keeps the caret, and asks for a look (Q8)', () => {
    expect(enter(drawn, at(b(1)), 1)).toEqual({ edit: { seq: 1, after: a(6), remove: null, text: ' ' }, caret: b(1), look: true })
    expect(enter(drawn, at(a(1)), 1)?.edit.after).toBeNull()
  })

  it('removes a whole grapheme, never half an emoji', () => {
    const emoji = drawnCharacters(charactersOf(paragraphsOf([{ id: a(1), style: 'body', chunks: [{ series: A, start: 2, text: 'x\u{1F44D}\u{1F3FD}', author: null, via: null }] }])), [])
    expect(backspace(emoji, at(a(4)), 1)?.edit.remove).toEqual({ from: a(3), to: a(4) })
  })
})

describe('moving the caret', () => {
  it('steps by grapheme, over a paragraph break, and never before the first break', () => {
    expect(caretStep(drawn, 3, -1)).toBe(2)
    expect(caretStep(drawn, 7, -1)).toBe(6)
    expect(caretStep(drawn, 6, 1)).toBe(7)
    expect(caretStep(drawn, 1, -1)).toBe(1)
    expect(caretStep(drawn, 12, 1)).toBe(12)
  })
})

describe('joining an edit to the one before it that has not gone yet', () => {
  const last: UnansweredEdit = { seq: 1, after: a(6), remove: null, text: 'ab' }

  it('adds typing at its end to it', () => {
    const joined = mergedInto(last, { seq: 2, after: { edit: 1, k: 1 }, remove: null, text: 'c' }, 100)
    expect(joined?.edit).toEqual({ ...last, text: 'abc' })
    expect(joined?.anchor({ edit: 2, k: 0 })).toEqual({ edit: 1, k: 2 })
  })

  it('takes Backspace off its end, and drops it when nothing is left', () => {
    expect(mergedInto(last, { seq: 2, after: { edit: 1, k: 0 }, remove: { from: { edit: 1, k: 1 }, to: { edit: 1, k: 1 } }, text: '' }, 100)?.edit).toEqual({ ...last, text: 'a' })
    expect(mergedInto(last, { seq: 2, after: a(6), remove: { from: { edit: 1, k: 0 }, to: { edit: 1, k: 1 } }, text: '' }, 100)?.edit).toBeNull()
  })

  it('types into a removal where it removed', () => {
    const removal: UnansweredEdit = { seq: 1, after: a(3), remove: { from: a(4), to: b(4) }, text: '' }
    expect(mergedInto(removal, { seq: 2, after: a(3), remove: null, text: 'x' }, 100)?.edit).toEqual({ ...removal, text: 'x' })
  })

  it('never joins a paragraph break to text, nor past the longest text a request may carry', () => {
    expect(mergedInto(last, { seq: 2, after: { edit: 1, k: 1 }, remove: null, text: ' ' }, 100)).toBeNull()
    expect(mergedInto(last, { seq: 2, after: { edit: 1, k: 1 }, remove: null, text: 'c' }, 2)).toBeNull()
    expect(mergedInto(last, { seq: 2, after: a(2), remove: null, text: 'c' }, 100)).toBeNull()
  })
})

describe('refusing before drawing where someone holds the words (D3120)', () => {
  const held = [{ from: b(2), to: b(4) }]

  it('refuses typing after a held character and removing one', () => {
    expect(touchesLock(drawn, { seq: 1, after: b(3), remove: null, text: 'x' }, held)).toBe(true)
    expect(touchesLock(drawn, { seq: 1, after: a(6), remove: { from: b(1), to: b(2) }, text: '' }, held)).toBe(true)
  })

  it('lets an edit through elsewhere, and one that puts nothing after a held character', () => {
    expect(touchesLock(drawn, { seq: 1, after: b(5), remove: null, text: 'x' }, held)).toBe(false)
    expect(touchesLock(drawn, { seq: 1, after: b(4), remove: { from: b(5), to: b(5) }, text: '' }, held)).toBe(false)
  })

  it('cannot tell, and so does not refuse, for a lock on characters the window does not draw', () => {
    expect(touchesLock(drawn, { seq: 1, after: b(3), remove: null, text: 'x' }, [{ from: [B, 90], to: b(4) }])).toBe(false)
  })
})
