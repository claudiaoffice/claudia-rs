import { describe, expect, it } from 'vitest'
import { graphemeAfter, graphemeBefore, scalarCount, scalarsOf, scalarsBeforeUnit, unitsBeforeScalar } from '~/lib/protocol-4/text-units'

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

  it('turns scalar values back into code units', () => {
    expect(unitsBeforeScalar(EMOJI, 0)).toBe(0)
    expect(unitsBeforeScalar(EMOJI, 2)).toBe(3)
    expect(unitsBeforeScalar(EMOJI, 3)).toBe(4)
  })

  it('stops at the end of the text for a count past it', () => {
    expect(unitsBeforeScalar(EMOJI, 9)).toBe(4)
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
