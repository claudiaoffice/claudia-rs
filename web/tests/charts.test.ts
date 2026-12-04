// What the screen and paper share of drawing a chart (E6.6, E6.33).
import { describe, expect, it } from 'vitest'
import { marginOf } from '~/lib/charts'

describe('the room around a plot', () => {
  it('is the same everywhere, with more where the figure asks for it (names at the ends of lines, D1885)', () => {
    expect(marginOf({ data: [], layout: {} })).toEqual({ t: 32, r: 16, b: 36, l: 48 })
    expect(marginOf({ data: [], layout: { margin: { r: 72 } } })).toEqual({ t: 32, r: 72, b: 36, l: 48 })
  })
})
