import { describe, expect, it } from 'vitest'
import { graphemeAfter, graphemeBefore, scalarCount, scalarsOf, scalarsBeforeUnit, wordAfter, wordBefore } from '~/lib/protocol-4/text-units'

// "a😀b": the emoji is one Unicode scalar value but two UTF-16 code units.
const EMOJI = 'a\u{1F600}b'
// "e" with a combining acute accent: two scalar values, one grapheme.
const ACCENT = 'xéy'

describe('UTF-16 code units and Unicode scalar values (D3123)', () => {
  it('counts an emoji as one character, as character ids do', () => {
    expect(scalarCount(EMOJI)).toBe(3)
    expect(scalarsOf(EMOJI)).toEqual(['a', '\u{1F600}', 'b'])
  })

  it('turns a code unit offset into the scalar values before it', () => {
    expect(scalarsBeforeUnit(EMOJI, 0)).toBe(0)
    expect(scalarsBeforeUnit(EMOJI, 1)).toBe(1)
    expect(scalarsBeforeUnit(EMOJI, 3)).toBe(2)
    expect(scalarsBeforeUnit(EMOJI, 4)).toBe(3)
  })

  it('counts an offset inside a surrogate pair as before the character', () => {
    expect(scalarsBeforeUnit(EMOJI, 2)).toBe(1)
  })


  it('stops at the end of the text for an offset past it', () => {
    expect(scalarsBeforeUnit(EMOJI, 9)).toBe(3)
  })
})

describe('moving by whole graphemes, as a caret does', () => {
  it('steps over an emoji and a letter with its accent at once, counted in scalar values', () => {
    expect(graphemeBefore(EMOJI, 2)).toBe(1)
    expect(graphemeAfter(EMOJI, 1)).toBe(2)
    expect(graphemeAfter(ACCENT, 1)).toBe(3)
    expect(graphemeBefore(ACCENT, 3)).toBe(1)
  })

  it('stays at the ends of the text', () => {
    expect(graphemeBefore(ACCENT, 0)).toBe(0)
    expect(graphemeAfter(ACCENT, 4)).toBe(4)
  })
})

describe('deleting by words', () => {
  it('goes back over the spaces and the word before the caret, and on over those after it', () => {
    expect(wordBefore('Hi there ', 9)).toBe(3)
    expect(wordAfter('Hi there', 2)).toBe(8)
  })

  it('takes a run of signs as a word of its own, and letters of any language as letters', () => {
    expect(wordBefore('there...', 8)).toBe(5)
    expect(wordBefore('über', 4)).toBe(0)
  })

  it('takes an emoji whole, with the invisible sign that makes it one', () => {
    expect(wordBefore('I \u2764\uFE0F', 4)).toBe(2)
    expect(wordAfter('\u2764\uFE0F x', 0)).toBe(2)
  })

  it('stays at the ends of the text, and counts in scalar values', () => {
    expect(wordBefore('Hi', 0)).toBe(0)
    expect(wordAfter('Hi', 2)).toBe(2)
    expect(wordBefore('a \u{1F600}b', 4)).toBe(3)
  })
})
