import { describe, expect, it } from 'vitest'
import type { CharId, TextParagraph } from '~/lib/protocol-4.generated'
import type { UnansweredEdit } from '~/lib/protocol-4/drawn-text'
import { answeredIds, editWithPlaces, placeAfterChange, removeAfterChange, withAnswered } from '~/lib/protocol-4/edit-places'
import { applyOperations, charactersOf, paragraphsOf } from '~/lib/protocol-4/window-text'

const A = 'a000000000000001'
const a = (n: number): CharId => [A, n]
const HELLO: TextParagraph[] = [{ id: a(1), style: 'body', chunks: [{ series: A, start: 2, text: 'Hello', author: 'Ana', via: null }] }]
const before = charactersOf(paragraphsOf(HELLO))
/** "Hello" with "ll" (A4, A5) deleted by someone else. */
const after = charactersOf(applyOperations(paragraphsOf(HELLO), [{ op: 'delete', char_ranges: [{ from: a(4), to: a(5) }] }]))

describe('places after someone else’s change', () => {
  it('moves a place after a deleted character to the nearest character before it that stays', () => {
    expect(placeAfterChange(before, after, a(5))).toEqual(a(3))
    expect(placeAfterChange(before, after, a(6))).toEqual(a(6))
  })

  it('leaves the head and unanswered characters alone', () => {
    expect(placeAfterChange(before, after, null)).toBeNull()
    expect(placeAfterChange(before, after, { edit: 1, k: 0 })).toEqual({ edit: 1, k: 0 })
  })

  it('shrinks a removal to what stays of it, or drops it', () => {
    expect(removeAfterChange(before, after, { from: a(4), to: a(6) })).toEqual({ from: a(6), to: a(6) })
    expect(removeAfterChange(before, after, { from: a(3), to: a(5) })).toEqual({ from: a(3), to: a(3) })
    expect(removeAfterChange(before, after, { from: a(4), to: a(5) })).toBeNull()
  })
})

describe('the characters an answered edit put in (matched by its answer, D3120)', () => {
  const typed = charactersOf(applyOperations(paragraphsOf(HELLO), [{ op: 'insert', after: a(6), chunk: { series: '~1', start: 1, text: ' you', author: 'Ana', via: null } }]))

  it('walks back from the answer’s cursor, one character for each it typed', () => {
    expect(answeredIds(typed, ['~1', 4], ' you')).toEqual([
      ['~1', 1],
      ['~1', 2],
      ['~1', 3],
      ['~1', 4],
    ])
  })

  it('finds nothing when the characters there are not what it typed, or the cursor is not held', () => {
    expect(answeredIds(typed, ['~1', 4], ' yoo')).toBeNull()
    expect(answeredIds(typed, ['~1', 9], 'u')).toBeNull()
    expect(answeredIds(typed, null, 'u')).toBeNull()
    expect(answeredIds(typed, ['~1', 2], 'abcHello y')).toBeNull()
  })

  it('names nothing for an edit that typed nothing', () => {
    expect(answeredIds(typed, null, '')).toEqual([])
  })

  it('turns places on the edit’s characters into their ids', () => {
    const ids: CharId[] = [a(7), a(8)]
    expect(withAnswered({ edit: 3, k: 1 }, 3, ids)).toEqual(a(8))
    expect(withAnswered({ edit: 4, k: 1 }, 3, ids)).toEqual({ edit: 4, k: 1 })
  })

  it('maps every place of a queued edit', () => {
    const edit: UnansweredEdit = { seq: 4, after: { edit: 3, k: 1 }, remove: { from: { edit: 3, k: 0 }, to: { edit: 3, k: 1 } }, text: 'x' }
    expect(editWithPlaces(edit, (anchor) => withAnswered(anchor, 3, [a(7), a(8)]))).toEqual({ seq: 4, after: a(8), remove: { from: a(7), to: a(8) }, text: 'x' })
  })
})
