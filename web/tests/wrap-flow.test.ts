import { describe, expect, it } from 'vitest'
import { floatFor, floatStyle, measureFloats, objectRect, takesRoom } from '~/lib/wrap-flow'

const paragraph = { left: 100, top: 50, width: 400 }

describe('which modes take room from the lines', () => {
  it('takes it for around and above-below only', () => {
    expect(['over', 'around', 'above-below', 'behind'].map((w) => takesRoom(w as never))).toEqual([false, true, true, false])
  })
  it('makes no float for the others', () => {
    expect(floatFor('over', 8, { left: 120, top: 60, width: 50, height: 50 }, paragraph)).toBeNull()
    expect(floatFor('behind', 8, { left: 120, top: 60, width: 50, height: 50 }, paragraph)).toBeNull()
  })
})

describe('around', () => {
  it('takes the left side for an object in the left half, from the edge to its far side and the gap', () => {
    const f = floatFor('around', 8, { left: 110, top: 80, width: 100, height: 60 }, paragraph)
    expect(f).toEqual({ side: 'left', width: 110 + 100 + 8 - 100, height: 76, top: 80 - 8 - 50 })
  })
  it('takes the right side for an object in the right half', () => {
    const f = floatFor('around', 8, { left: 380, top: 80, width: 100, height: 60 }, paragraph)
    expect(f).toEqual({ side: 'right', width: 500 - (380 - 8), height: 76, top: 22 })
  })
  it('never starts above its paragraph, ends where the band ends, and never reaches past it', () => {
    // the band is 12 to 58; the paragraph starts at 50: the float covers 50 to 58
    const f = floatFor('around', 8, { left: 90, top: 20, width: 700, height: 30 }, paragraph)
    expect(f?.top).toBe(0)
    expect(f?.height).toBe(8)
    expect(f?.width).toBeLessThanOrEqual(paragraph.width)
    expect(f?.width).toBeGreaterThanOrEqual(0)
  })
  it('takes no room in a paragraph the band has ended above', () => {
    expect(floatFor('around', 8, { left: 120, top: 0, width: 50, height: 30 }, paragraph)).toBeNull()
  })
  it('takes no room that is not there when the object is left of the paragraph', () => {
    expect(floatFor('around', 0, { left: 0, top: 60, width: 50, height: 50 }, paragraph)).toBeNull()
  })
})

describe('above and below', () => {
  it('takes the whole width, as high as the object and its gap above and below', () => {
    expect(floatFor('above-below', 10, { left: 150, top: 90, width: 80, height: 40 }, paragraph)).toEqual({
      side: 'left',
      width: 400,
      height: 60,
      top: 30,
    })
  })
  it('keeps the same room whatever the width of the object', () => {
    const narrow = floatFor('above-below', 8, { left: 150, top: 90, width: 20, height: 40 }, paragraph)
    const wide = floatFor('above-below', 8, { left: 150, top: 90, width: 300, height: 40 }, paragraph)
    expect(narrow).toEqual(wide)
  })
})

describe('where the object is drawn', () => {
  const column = { left: 100, top: 0, width: 400, height: 1000 }
  it('is the anchor, moved by the offset', () => {
    expect(objectRect({ left: 120, top: 200 }, { dx: 30, dy: -10 }, 80, 50, column)).toEqual({ left: 150, top: 190, width: 80, height: 50 })
  })
  it('is kept inside the column, the left edge winning when it is wider', () => {
    expect(objectRect({ left: 450, top: 0 }, { dx: 90 }, 100, 50, column).left).toBe(400)
    expect(objectRect({ left: 120, top: 0 }, {}, 600, 50, column).left).toBe(100)
  })
  it('keeps the box that holds a turned object inside the column, as print does (UX-51, D1704)', () => {
    // 100 × 50 turned a quarter is 50 wide about the frame's centre: the frame may reach 25 past the column's edge
    expect(objectRect({ left: 450, top: 0 }, { dx: 90 }, 100, 50, column, 90)).toEqual({ left: 425, top: 0, width: 100, height: 50 })
    expect(objectRect({ left: 50, top: 0 }, {}, 100, 50, column, 90).left).toBe(75)
  })
})

describe('the style of the float', () => {
  it('hides a box that has no float yet', () => {
    expect(floatStyle(undefined)).toEqual({ display: 'none' })
  })
  it('floats it to its side from the top of its paragraph, shaped so that only the band takes room (D1705)', () => {
    // the lines above the band, in the same paragraph, stay where they are: the float's area starts 22 down
    expect(floatStyle({ side: 'right', width: 120, height: 76, top: 22 })).toEqual({ float: 'right', width: '120px', height: '98px', shapeOutside: 'inset(22px 0px 0px 0px)' })
  })
})

describe('measuring the floats of a page', () => {
  /** A page of paragraphs `lineHeight` high with `lines` lines each: a float that is put in pushes down every paragraph
   * below the one it is in by the room it takes there (what a float above-below does to the lines under it). */
  const column = { left: 100, top: 0, width: 400, height: 1000 }
  function page(paragraphs: string[], lineHeight = 20, lines = 3, jump = 0) {
    // `jump`: how far the browser moves the view when the floats are taken out of the lines (it keeps what is shown)
    let scrolled = 0
    const put = new Map<string, { paragraph: string; f: ReturnType<typeof floatFor> }>()
    const shift = (paragraph: string) => {
      let down = 0
      for (const p of put.values()) {
        if (paragraphs.indexOf(p.paragraph) < paragraphs.indexOf(paragraph) && p.f?.width === 400) down += p.f.height
      }
      return down
    }
    const top = (paragraph: string) => paragraphs.indexOf(paragraph) * lineHeight * lines + shift(paragraph) - scrolled
    const calls: string[] = []
    const host = {
      clear: () => {
        put.clear()
        scrolled = jump
        calls.push('clear')
      },
      origin: () => ({ left: 100, top: -scrolled }),
      column: () => column,
      spotOf: (paragraph: string) => ({ left: 100, top: top(paragraph) }),
      paragraphOf: (paragraph: string) => ({ left: 100, top: top(paragraph), width: 400 }),
      hostOf: (y: number) => [...paragraphs].reverse().find((b) => top(b) <= y) ?? paragraphs[0] ?? null,
      put: (id: string, f: ReturnType<typeof floatFor>, host: string) => {
        put.set(id, { paragraph: host, f })
        calls.push(`put ${id} in ${host}`)
        return f
      },
    }
    return { host, calls }
  }
  const hung = (id: string, paragraph: string, wrap: 'around' | 'above-below', rotation = 0) => ({ id, paragraph, offset: 0, wrap, gap: 8, w: 80, h: 40, rotation })

  it('measures the second object with the first one in the lines, and the first with nothing before it', () => {
    const { host } = page(['b1', 'b2'])
    const { floats, spots } = measureFloats([hung('b1-x', 'b1', 'above-below'), hung('b2-x', 'b2', 'above-below')], host)
    expect(spots.get('b1:0')?.top).toBe(0)
    // the second paragraph, pushed down by the room of the first: 40 and the gap below it (the gap above is above the text)
    expect(spots.get('b2:0')?.top).toBe(60 + 48)
    expect(Object.keys(floats)).toEqual(['b1-x', 'b2-x'])
  })

  it('keeps the band print keeps: from a gap above the object to a gap below it (CODE-116, D1703)', () => {
    const { host } = page(['b1', 'b2'])
    const { floats, hosts } = measureFloats([hung('b2-x', 'b2', 'above-below')], host)
    // the object at 60, 40 high: the band is 52 to 108, in the first paragraph from 52 on (its lines are 0 to 60)
    expect(hosts).toEqual({ 'b2-x': 'b1' })
    expect(floats['b2-x']).toEqual({ side: 'left', width: 400, top: 52, height: 56 })
  })

  it('hangs the room of a turned object in the paragraph where the box that holds it starts (UX-51, D1704, D1705)', () => {
    // 80 × 40 turned a quarter in the third paragraph (at 120): 40 wide and 80 high about its centre, from 100 to 180
    const { host, calls } = page(['b1', 'b2', 'b3'])
    const { floats, hosts } = measureFloats([hung('b3-x', 'b3', 'above-below', 90)], host)
    expect(hosts).toEqual({ 'b3-x': 'b2' })
    expect(floats['b3-x']).toEqual({ side: 'left', width: 400, top: 100 - 8 - 60, height: 80 + 16 })
    expect(calls).toContain('put b3-x in b2')
  })

  it('keeps what the page made of a float that met another one', () => {
    const { host } = page(['b1'])
    const shortened = { side: 'left' as const, width: 400, top: 0, height: 10 }
    const { floats } = measureFloats([hung('b1-x', 'b1', 'above-below')], { ...host, put: () => shortened })
    expect(floats['b1-x']).toEqual(shortened)
  })

  it('keeps each place from the top left of the text, so a view that moves while it measures does not move them', () => {
    const still = page(['b1', 'b2'])
    const moved = page(['b1', 'b2'], 20, 3, 150)
    const list = [hung('b1-x', 'b1', 'above-below'), hung('b2-x', 'b2', 'above-below')]
    expect([...measureFloats(list, moved.host).spots]).toEqual([...measureFloats(list, still.host).spots])
  })

  it('starts by taking every float out of the lines', () => {
    const { host, calls } = page(['b1'])
    measureFloats([hung('b1-x', 'b1', 'around')], host)
    expect(calls[0]).toBe('clear')
  })

  it('gives the same floats when it is run again on the same text', () => {
    const { host } = page(['b1', 'b2', 'b3'])
    const list = [hung('b1-x', 'b1', 'above-below'), hung('b2-x', 'b2', 'around'), hung('b3-x', 'b3', 'above-below')]
    const first = measureFloats(list, host)
    const second = measureFloats(list, host)
    expect(second.floats).toEqual(first.floats)
    expect([...second.spots]).toEqual([...first.spots])
  })

  it('puts the float of an object that takes no room as none', () => {
    const { host, calls } = page(['b1'])
    const { floats } = measureFloats([{ ...hung('b1-x', 'b1', 'around'), wrap: 'over' }], host)
    expect(floats).toEqual({})
    expect(calls).toContain('put b1-x in b1')
  })

  it('leaves out an object whose paragraph is not on the page', () => {
    const missing = { clear() {}, origin: () => ({ left: 0, top: 0 }), column: () => column, spotOf: () => null, paragraphOf: () => null, hostOf: () => null, put: () => null }
    expect(measureFloats([hung('x', 'b9', 'around')], missing).floats).toEqual({})
  })
})
