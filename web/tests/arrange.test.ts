import { describe, expect, it } from 'vitest'

import { alignMoves, alignPreview, alignedAt, anchorOf, barPlace, referenceBox, type Placed } from '~/lib/arrange'

// The shapes of the spec (specs/creates/arrange-bar.feature): three boxes 200 wide and 150 high.
const heat: Placed = { id: 'heat', box: { x: 100, y: 200, w: 200, h: 150 }, at: { x: 100, y: 200 } }
const rail: Placed = { id: 'rail', box: { x: 400, y: 260, w: 200, h: 150 }, at: { x: 400, y: 260 } }
const solar: Placed = { id: 'solar', box: { x: 700, y: 230, w: 200, h: 150 }, at: { x: 700, y: 230 } }
const slide = { x: 0, y: 0, w: 1600, h: 900 }

describe('the anchor (D2502)', () => {
  it('is the object picked last', () => {
    expect(anchorOf(['rail', 'solar', 'heat'], null)).toBe('heat')
  })

  it('is the one the pin was moved to, while that one is still selected', () => {
    expect(anchorOf(['rail', 'solar', 'heat'], 'rail')).toBe('rail')
    expect(anchorOf(['solar', 'heat'], 'rail')).toBe('heat')
  })

  it('is none for nothing selected', () => {
    expect(anchorOf([], 'rail')).toBeNull()
  })
})

describe('what the objects line up with', () => {
  it('is the anchor\'s box, the box around the selection, or the slide', () => {
    const placed = [heat, rail, solar]
    expect(referenceBox('anchor', placed, 'rail', slide)).toEqual(rail.box)
    expect(referenceBox('selection', placed, 'rail', slide)).toEqual({ x: 100, y: 200, w: 800, h: 210 })
    expect(referenceBox('slide', placed, 'rail', slide)).toEqual(slide)
  })

  it('is the slide for one object alone, whatever is chosen', () => {
    expect(referenceBox('anchor', [rail], 'rail', slide)).toEqual(slide)
    expect(referenceBox('selection', [rail], 'rail', slide)).toEqual(slide)
  })
})

describe('aligning', () => {
  it('[must not break: E10.37] moves every other object to the anchor\'s top, and the anchor stays', () => {
    // The key risk of E10.37: an alignment that moves the wrong objects, or by the wrong amount.
    const moves = alignMoves([heat, rail, solar], 'top', heat.box)
    expect(moves).toEqual([
      { id: 'rail', x: 400, y: 200 },
      { id: 'solar', x: 700, y: 200 },
    ])
  })

  it('lines up left edges, right edges and centres', () => {
    expect(alignMoves([heat, rail], 'left', rail.box)).toEqual([{ id: 'heat', x: 400, y: 200 }])
    expect(alignMoves([heat, rail], 'right', { x: 0, y: 0, w: 1000, h: 10 })).toEqual([
      { id: 'heat', x: 800, y: 200 },
      { id: 'rail', x: 800, y: 260 },
    ])
    expect(alignMoves([rail], 'centre', slide)).toEqual([{ id: 'rail', x: 700, y: 260 }])
  })

  it('lines up middles and bottoms', () => {
    expect(alignMoves([heat, rail], 'bottom', { x: 0, y: 0, w: 10, h: 410 })).toEqual([{ id: 'heat', x: 100, y: 260 }])
    expect(alignMoves([rail], 'middle', slide)).toEqual([{ id: 'rail', x: 400, y: 375 }])
  })

  it('moves an object by its outline, so a turned one keeps its own place in its anchor', () => {
    // a turned box: its outline is wider than its frame, and its anchor is where the frame starts
    const turned: Placed = { id: 't', box: { x: 80, y: 180, w: 240, h: 190 }, at: { x: 100, y: 200 } }
    expect(alignMoves([turned], 'left', { x: 0, y: 0, w: 10, h: 10 })).toEqual([{ id: 't', x: 20, y: 200 }])
  })

  it('leaves out what lies there already', () => {
    expect(alignMoves([heat, rail], 'top', { x: 0, y: 200, w: 10, h: 10 })).toEqual([{ id: 'rail', x: 400, y: 200 }])
  })

  it('rounds a centre on an odd width to whole units', () => {
    const odd: Placed = { id: 'odd', box: { x: 0, y: 0, w: 101, h: 10 }, at: { x: 0, y: 0 } }
    expect(alignMoves([odd], 'centre', { x: 0, y: 0, w: 200, h: 10 })).toEqual([{ id: 'odd', x: 50, y: 0 }])
  })
})

describe('the preview: ghosts where the objects will go, before anything moves', () => {
  it('shows a ghost for each object that will move, where its outline will lie', () => {
    const preview = alignPreview([heat, rail, solar], 'top', heat.box)
    expect(preview.ghosts).toEqual([
      { id: 'rail', box: { x: 400, y: 200, w: 200, h: 150 } },
      { id: 'solar', box: { x: 700, y: 200, w: 200, h: 150 } },
    ])
  })

  it('agrees with the moves that a click makes', () => {
    const placed = [heat, rail, solar]
    for (const edge of ['left', 'centre', 'right', 'top', 'middle', 'bottom'] as const) {
      const moved = alignMoves(placed, edge, rail.box).map((m) => m.id)
      expect(alignPreview(placed, edge, rail.box).ghosts.map((g) => g.id)).toEqual(moved)
    }
  })

  it('draws the line they meet at: across the slide for tops, middles and bottoms, down it for the others', () => {
    expect(alignPreview([heat, rail], 'top', heat.box).line).toEqual({ across: true, at: 200 })
    expect(alignPreview([heat, rail], 'centre', rail.box).line).toEqual({ across: false, at: 500 })
  })

  it('shows no ghost where everything lies there already, but still the line', () => {
    const preview = alignPreview([heat], 'top', { x: 0, y: 200, w: 10, h: 10 })
    expect(preview.ghosts).toEqual([])
    expect(preview.line).toEqual({ across: true, at: 200 })
  })
})

describe('the line the objects were aligned at, to be said', () => {
  it('is the edge or the centre line of the reference', () => {
    expect(alignedAt('top', heat.box)).toBe(200)
    expect(alignedAt('right', heat.box)).toBe(300)
    expect(alignedAt('middle', heat.box)).toBe(275)
    expect(alignedAt('centre', slide)).toBe(800)
  })
})

describe('where the bar lies, in screen pixels, always within the slide (the slide clips what lies outside it)', () => {
  const slidePx = { w: 480, h: 270 }
  const bar = { w: 300, h: 36 }

  it('lies above the selection when there is room', () => {
    expect(barPlace({ x: 100, y: 120, w: 100, h: 50 }, slidePx, bar, 8)).toEqual({ left: 100, top: 76 })
  })

  it('lies below the selection when there is no room above', () => {
    expect(barPlace({ x: 100, y: 20, w: 100, h: 50 }, slidePx, bar, 8)).toEqual({ left: 100, top: 78 })
  })

  it('lies over the top of the selection when there is room neither above nor below', () => {
    expect(barPlace({ x: 100, y: 20, w: 100, h: 230 }, slidePx, bar, 8)).toEqual({ left: 100, top: 28 })
  })

  it('is kept from running off the right edge', () => {
    expect(barPlace({ x: 400, y: 120, w: 60, h: 50 }, slidePx, bar, 8)).toEqual({ left: 180, top: 76 })
  })
})
