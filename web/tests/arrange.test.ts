import { describe, expect, it } from 'vitest'

import { alignMoves, alignPreview, alignedAt, anchorOf, barPlace, distributeMoves, movesPreview, referenceBox, sizePreview, sizeResizes, type Placed, type Sized } from '~/lib/arrange'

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

describe('distributing (D2503)', () => {
  // three boxes 200 wide in a row, the middle one too far left: the gaps are 50 and 150
  const a: Placed = { id: 'a', box: { x: 100, y: 200, w: 200, h: 150 }, at: { x: 100, y: 200 } }
  const b: Placed = { id: 'b', box: { x: 350, y: 300, w: 200, h: 150 }, at: { x: 350, y: 300 } }
  const c: Placed = { id: 'c', box: { x: 700, y: 100, w: 200, h: 150 }, at: { x: 700, y: 100 } }

  it('[must not break: E10.37] evenly: the outer objects stay and the gaps between come out the same', () => {
    expect(distributeMoves([c, a, b], 'across', null, 'selection', null, slide)).toEqual([{ id: 'b', x: 400, y: 300 }])
  })

  it('goes by where the objects lie, not by the order they were picked', () => {
    expect(distributeMoves([b, c, a], 'across', null, 'anchor', 'a', slide)).toEqual([{ id: 'b', x: 400, y: 300 }])
  })

  it('down: by the top edges, and only up or down', () => {
    // tops 100, 200 and 300, each 150 high: from 100 to 450, so the gaps are -50 each, as they are now
    expect(distributeMoves([a, b, c], 'down', null, 'selection', null, slide)).toEqual([])
    const d: Placed = { id: 'd', box: { x: 0, y: 260, w: 10, h: 40 }, at: { x: 0, y: 260 } }
    const e: Placed = { id: 'e', box: { x: 0, y: 500, w: 10, h: 40 }, at: { x: 0, y: 500 } }
    const f: Placed = { id: 'f', box: { x: 0, y: 0, w: 10, h: 40 }, at: { x: 0, y: 0 } }
    expect(distributeMoves([d, e, f], 'down', null, 'selection', null, slide)).toEqual([{ id: 'd', x: 0, y: 250 }])
  })

  it('evenly relative to the slide: the outer objects go to its edges', () => {
    expect(distributeMoves([a, b, c], 'across', null, 'slide', null, slide)).toEqual([
      { id: 'a', x: 0, y: 200 },
      { id: 'b', x: 700, y: 300 },
      { id: 'c', x: 1400, y: 100 },
    ])
  })

  it('makes the first gaps one unit wider when the room does not divide evenly', () => {
    const narrow: Placed = { ...c, box: { ...c.box, x: 701 }, at: { x: 701, y: 100 } }
    // from 100 to 901, 201 left for two gaps: 101 and 100
    expect(distributeMoves([a, b, narrow], 'across', null, 'selection', null, slide)).toEqual([{ id: 'b', x: 401, y: 300 }])
  })

  it('with a fixed gap, relative to the selection, the first stays and the others follow it', () => {
    expect(distributeMoves([a, b, c], 'across', 20, 'selection', null, slide)).toEqual([
      { id: 'b', x: 320, y: 300 },
      { id: 'c', x: 540, y: 100 },
    ])
  })

  it('with a fixed gap, relative to the anchor, the anchor stays and the others line up before and after it', () => {
    expect(distributeMoves([a, b, c], 'across', 20, 'anchor', 'b', slide)).toEqual([
      { id: 'a', x: 130, y: 200 },
      { id: 'c', x: 570, y: 100 },
    ])
  })

  it('with a fixed gap, relative to the slide, the row is centred on it', () => {
    // 3 × 200 + 2 × 20 = 640 wide, from 480 to 1120
    expect(distributeMoves([a, b, c], 'across', 20, 'slide', null, slide)).toEqual([
      { id: 'a', x: 480, y: 200 },
      { id: 'b', x: 700, y: 300 },
      { id: 'c', x: 920, y: 100 },
    ])
  })

  it('shows the same ghosts as any move, and no line', () => {
    const moves = distributeMoves([a, b, c], 'across', null, 'selection', null, slide)
    expect(movesPreview([a, b, c], moves)).toEqual({ ghosts: [{ id: 'b', box: { x: 400, y: 300, w: 200, h: 150 } }], line: null })
  })
})

describe('same width, height or size (D2504)', () => {
  const wide: Sized = { id: 'wide', frame: { x: 100, y: 100, w: 400, h: 100 }, rotation: 0, aspect: null }
  const tall: Sized = { id: 'tall', frame: { x: 600, y: 100, w: 100, h: 300 }, rotation: 0, aspect: null }
  const small: Sized = { id: 'small', frame: { x: 800, y: 100, w: 50, h: 50 }, rotation: 0, aspect: null }

  it('[must not break: E10.37] gives the others the anchor\'s width, and the anchor keeps its own', () => {
    expect(sizeResizes([wide, tall, small], 'width', 'anchor', 'tall')).toEqual([
      { id: 'wide', w: 100, h: 100 },
      { id: 'small', w: 100, h: 50 },
    ])
  })

  it('gives the height, or both', () => {
    expect(sizeResizes([wide, tall], 'height', 'anchor', 'tall')).toEqual([{ id: 'wide', w: 400, h: 300 }])
    expect(sizeResizes([wide, small], 'size', 'anchor', 'wide')).toEqual([{ id: 'small', w: 400, h: 100 }])
  })

  it('relative to the selection or the slide: the widest width and the tallest height, each on its own', () => {
    const largest = [
      { id: 'wide', w: 400, h: 300 },
      { id: 'tall', w: 400, h: 300 },
      { id: 'small', w: 400, h: 300 },
    ]
    expect(sizeResizes([wide, tall, small], 'size', 'selection', 'small')).toEqual(largest)
    expect(sizeResizes([wide, tall, small], 'size', 'slide', 'small')).toEqual(largest)
  })

  it('lets a picture keep its proportions: it takes the width asked, or the height for the same height', () => {
    const photo: Sized = { id: 'photo', frame: { x: 0, y: 0, w: 200, h: 100 }, rotation: 0, aspect: 2 }
    expect(sizeResizes([photo, tall], 'width', 'anchor', 'tall')).toEqual([{ id: 'photo', w: 100, h: 50 }])
    expect(sizeResizes([photo, tall], 'height', 'anchor', 'tall')).toEqual([{ id: 'photo', w: 600, h: 300 }])
    expect(sizeResizes([photo, tall], 'size', 'anchor', 'tall')).toEqual([{ id: 'photo', w: 100, h: 50 }])
  })

  it('shows a ghost where each resized object will lie, its top-left corner kept', () => {
    const resizes = sizeResizes([wide, tall], 'height', 'anchor', 'tall')
    expect(sizePreview([wide, tall], resizes)).toEqual({ ghosts: [{ id: 'wide', box: { x: 100, y: 100, w: 400, h: 300 } }], line: null })
  })

  it('draws a turned object\'s ghost around its turned outline', () => {
    const turned: Sized = { ...small, rotation: 90 }
    const ghost = sizePreview([turned], [{ id: 'small', w: 100, h: 50 }]).ghosts[0]!.box
    expect([ghost.w, ghost.h]).toEqual([50, 100])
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
