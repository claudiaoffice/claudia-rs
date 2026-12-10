import { describe, expect, it } from 'vitest'
import { dropPlace, gapAt } from '~/lib/slide-order'

describe('dragging a slide tab (E10.1, D2222)', () => {
  it('marks the gap before a tab in its left half and after it in its right half', () => {
    expect(gapAt(105, 100, 40, 2)).toBe(2)
    expect(gapAt(135, 100, 40, 2)).toBe(3)
  })
  it('puts the slide where it is dropped, its own place taken out first', () => {
    expect(dropPlace(0, 4)).toBe(3) // the first slide after the fourth: the last of four
    expect(dropPlace(3, 0)).toBe(0) // the last before the first
    expect(dropPlace(1, 3)).toBe(2)
  })
  it('does nothing when it lands where it is', () => {
    expect(dropPlace(2, 2)).toBeNull()
    expect(dropPlace(2, 3)).toBeNull()
  })
})
