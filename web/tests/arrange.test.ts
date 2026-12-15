import { describe, expect, it } from 'vitest'

import { ALIGN_TO, alignMoves, alignPreview, alignedAt, anchorOf, areaOf, barPlace, contentArea, distributeMoves, dockMoves, gridAlignMoves, gridAlignPreview, heldAmong, movesPreview, reachFrames, reachPreview, referenceBox, sizePreview, sizeResizes, stackMoves, swapMoves, wholeRow, type Fitted, type Placed, type Sized } from '~/lib/arrange'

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

describe('stacking (D2505)', () => {
  it('[must not break: E10.37] puts the objects edge to edge in the order picked, the anchor staying', () => {
    // picked Solar, Heat, Rail: Rail is the anchor and stays at 400
    expect(stackMoves([solar, heat, rail], 'across', 'anchor', 'rail', slide)).toEqual([
      { id: 'solar', x: 0, y: 230 },
      { id: 'heat', x: 200, y: 200 },
    ])
  })

  it('relative to the selection keeps the first picked; relative to the slide centres the row', () => {
    expect(stackMoves([rail, heat, solar], 'across', 'selection', 'solar', slide)).toEqual([
      { id: 'heat', x: 600, y: 200 },
      { id: 'solar', x: 800, y: 230 },
    ])
    expect(stackMoves([heat, rail, solar], 'across', 'slide', 'solar', slide)).toEqual([
      { id: 'heat', x: 500, y: 200 },
      { id: 'rail', x: 700, y: 260 },
      { id: 'solar', x: 900, y: 230 },
    ])
  })

  it('down: a column, each keeping its place across', () => {
    expect(stackMoves([heat, rail], 'down', 'selection', 'rail', slide)).toEqual([{ id: 'rail', x: 400, y: 350 }])
  })

  it('moves a row that would run off the slide back onto it, the anchor too', () => {
    // Rail first, then Heat the anchor at 100: Rail would start at -100, so the row starts at 0
    expect(stackMoves([rail, heat], 'across', 'anchor', 'heat', slide)).toEqual([
      { id: 'rail', x: 0, y: 260 },
      { id: 'heat', x: 200, y: 200 },
    ])
  })
})

describe('the whole row of a stack, as it is sent (D2505)', () => {
  it('holds every object picked, those that stay where they are too, in the order picked', () => {
    const picked = [solar, heat, rail]
    expect(wholeRow(picked, stackMoves(picked, 'across', 'anchor', 'rail', slide))).toEqual([
      { id: 'solar', x: 0, y: 230 },
      { id: 'heat', x: 200, y: 200 },
      { id: 'rail', x: 400, y: 260 },
    ])
  })
})

describe('what a colleague holds (D2501)', () => {
  it('[must not break: E10.37] finds every selected object somebody else holds, the anchor too', () => {
    const held = new Map([['solar', 'ben'], ['elsewhere', 'cara']])
    expect(heldAmong(['heat', 'rail', 'solar'], held)).toEqual([{ id: 'solar', user: 'ben' }])
    expect(heldAmong(['heat', 'rail'], held)).toEqual([])
  })
})

describe('docking (D2506)', () => {
  it('moves the others up to the anchor, those before it to its near edge, those after to its far edge', () => {
    expect(dockMoves([heat, solar, rail], 'across', 'rail')).toEqual([
      { id: 'heat', x: 200, y: 200 },
      { id: 'solar', x: 600, y: 230 },
    ])
  })

  it('lines several on one side up behind each other, the nearest touching the anchor', () => {
    expect(dockMoves([heat, rail, solar], 'across', 'heat')).toEqual([
      { id: 'rail', x: 300, y: 260 },
      { id: 'solar', x: 500, y: 230 },
    ])
  })

  it('down, by the centres; an object touching already stays', () => {
    const below: Placed = { id: 'below', box: { x: 100, y: 350, w: 50, h: 50 }, at: { x: 100, y: 350 } }
    const above: Placed = { id: 'above', box: { x: 600, y: 0, w: 50, h: 50 }, at: { x: 600, y: 0 } }
    expect(dockMoves([below, above, heat], 'down', 'heat')).toEqual([{ id: 'above', x: 600, y: 150 }])
  })
})

describe('swapping (D2508)', () => {
  it('exchanges the top-left corners of two objects', () => {
    expect(swapMoves([heat, solar])).toEqual([
      { id: 'heat', x: 700, y: 230 },
      { id: 'solar', x: 100, y: 200 },
    ])
  })

  it('does nothing with more or fewer than two', () => {
    expect(swapMoves([heat, rail, solar])).toEqual([])
    expect(swapMoves([heat])).toEqual([])
  })
})

describe('fill and stretch (D2507)', () => {
  const fitted = (p: Placed, more: Partial<Fitted> = {}): Fitted => ({ id: p.id, frame: p.box, at: p.at, rotation: 0, aspect: null, ...more })

  it('fill closes the gap up to the anchor\'s near edge, the far edge kept', () => {
    expect(reachFrames([fitted(heat), fitted(rail), fitted(solar)], 'fill', 'across', 'rail')).toEqual([
      { id: 'heat', x: 100, y: 200, w: 300, h: 150 },
      { id: 'solar', x: 600, y: 230, w: 300, h: 150 },
    ])
  })

  it('stretch reaches the anchor\'s far edge', () => {
    expect(reachFrames([fitted(heat), fitted(rail)], 'stretch', 'across', 'rail')).toEqual([{ id: 'heat', x: 100, y: 200, w: 500, h: 150 }])
    expect(reachFrames([fitted(solar), fitted(rail)], 'stretch', 'across', 'rail')).toEqual([{ id: 'solar', x: 400, y: 230, w: 500, h: 150 }])
  })

  it('down: fill leaves an object overlapping the anchor as it is, stretch makes it span both', () => {
    // Heat 200–350 and Rail 260–410 overlap down
    expect(reachFrames([fitted(heat), fitted(rail)], 'fill', 'down', 'rail')).toEqual([])
    expect(reachFrames([fitted(heat), fitted(rail)], 'stretch', 'down', 'rail')).toEqual([{ id: 'heat', x: 100, y: 200, w: 200, h: 210 }])
  })

  it('moves the anchor place by as much as the near edge moved, so a member of a group stays in its plane', () => {
    const member = fitted(solar, { at: { x: 30, y: 40 } })
    expect(reachFrames([member, fitted(rail)], 'fill', 'across', 'rail')).toEqual([{ id: 'solar', x: -70, y: 40, w: 300, h: 150 }])
  })

  it('lets a picture keep its proportions from its top edge, and leaves a turned object as it is', () => {
    const photo = fitted(heat, { aspect: 2 })
    expect(reachFrames([photo, fitted(rail)], 'fill', 'across', 'rail')).toEqual([{ id: 'heat', x: 100, y: 200, w: 300, h: 150 }])
    const wide = fitted(heat, { aspect: 4 / 3 })
    expect(reachFrames([wide, fitted(rail)], 'stretch', 'across', 'rail')).toEqual([{ id: 'heat', x: 100, y: 200, w: 500, h: 375 }])
    expect(reachFrames([fitted(heat, { rotation: 30 }), fitted(rail)], 'fill', 'across', 'rail')).toEqual([])
    expect(reachFrames([fitted(heat, { rotation: 180 }), fitted(rail)], 'fill', 'across', 'rail')).toHaveLength(1)
  })

  it('shows a ghost where each changed object will lie', () => {
    const all = [fitted(heat), fitted(rail)]
    expect(reachPreview(all, reachFrames(all, 'fill', 'across', 'rail'))).toEqual({ ghosts: [{ id: 'heat', box: { x: 100, y: 200, w: 300, h: 150 } }], line: null })
  })
})

describe('relative to the content area: the box around the placeholders of the slide\'s layout (D2509)', () => {
  // a layout with a title at the top and a body below it: the content area is 100 to 1500 across, 80 to 820 down
  const content = { x: 100, y: 80, w: 1400, h: 740 }

  it('is offered after the slide, then the grid comes', () => {
    expect(ALIGN_TO).toEqual(['anchor', 'selection', 'slide', 'content', 'grid'])
  })

  it('is the box around the placeholders, or none for a layout without any', () => {
    expect(contentArea([{ x: 100, y: 80, w: 1400, h: 120 }, { x: 100, y: 240, w: 1400, h: 580 }])).toEqual(content)
    expect(contentArea([])).toBeNull()
  })

  it('stands in for the slide; a layout without placeholders leaves the slide', () => {
    expect(areaOf('content', slide, content)).toEqual(content)
    expect(areaOf('content', slide, null)).toEqual(slide)
    expect(areaOf('slide', slide, content)).toEqual(slide)
    expect(areaOf('grid', slide, content)).toEqual(slide)
  })

  it('[must not break: E10.37] aligns at the content area\'s edge, as at the slide\'s', () => {
    const placed = [heat, rail, solar]
    expect(referenceBox('content', placed, 'rail', content)).toEqual(content)
    expect(alignMoves(placed, 'left', referenceBox('content', placed, 'rail', content))).toEqual([
      { id: 'rail', x: 100, y: 260 },
      { id: 'solar', x: 100, y: 230 },
    ])
  })

  it('distributes evenly from edge to edge of the content area, and centres a fixed gap in it', () => {
    // 1400 wide, 600 taken: two gaps of 400
    expect(distributeMoves([heat, rail, solar], 'across', null, 'content', 'solar', content)).toEqual([
      { id: 'rail', x: 700, y: 260 },
      { id: 'solar', x: 1300, y: 230 },
    ])
    // 600 and two gaps of 100 make 800, centred in 1400 from 100: starts at 400
    expect(distributeMoves([heat, rail, solar], 'across', 100, 'content', 'solar', content)).toEqual([
      { id: 'heat', x: 400, y: 200 },
      { id: 'rail', x: 700, y: 260 },
      { id: 'solar', x: 1000, y: 230 },
    ])
  })

  it('centres a stacked row in the content area', () => {
    expect(stackMoves([heat, rail], 'down', 'content', 'rail', content)).toEqual([
      { id: 'heat', x: 100, y: 300 },
      { id: 'rail', x: 400, y: 450 },
    ])
  })
})

describe('relative to the grid: each object to its own nearest grid line (D2510)', () => {
  const grid = 50
  const off: Placed = { id: 'off', box: { x: 130, y: 210, w: 200, h: 150 }, at: { x: 130, y: 210 } }
  const near: Placed = { id: 'near', box: { x: 420, y: 240, w: 150, h: 100 }, at: { x: 420, y: 240 } }

  it('[must not break: E10.37] moves each object\'s edge to the grid line nearest to it, not to one line for all', () => {
    expect(gridAlignMoves([off, near], 'left', grid, slide)).toEqual([
      { id: 'off', x: 150, y: 210 },
      { id: 'near', x: 400, y: 240 },
    ])
    expect(gridAlignMoves([off, near], 'bottom', grid, slide)).toEqual([
      { id: 'off', x: 130, y: 200 },
      { id: 'near', x: 420, y: 250 },
    ])
  })

  it('takes centres and middles to the nearest line too; halfway goes on, as a drag snaps', () => {
    // off's centre is at 230: 250 is nearer; near's middle is at 290: 300 is nearer
    expect(gridAlignMoves([off], 'centre', grid, slide)).toEqual([{ id: 'off', x: 150, y: 210 }])
    expect(gridAlignMoves([near], 'middle', grid, slide)).toEqual([{ id: 'near', x: 420, y: 250 }])
    const half: Placed = { id: 'half', box: { x: 125, y: 0, w: 10, h: 10 }, at: { x: 125, y: 0 } }
    expect(gridAlignMoves([half], 'left', grid, slide)).toEqual([{ id: 'half', x: 150, y: 0 }])
  })

  it('leaves out an object on a grid line already', () => {
    expect(gridAlignMoves([heat, off], 'left', grid, slide)).toEqual([{ id: 'off', x: 150, y: 210 }])
  })

  it('takes the line on the other side when the nearest would put the object off the slide', () => {
    // its left edge at 1580 is nearest 1600, which would put its right edge at 1620: 1550 it is
    const edge: Placed = { id: 'edge', box: { x: 1580, y: 0, w: 20, h: 10 }, at: { x: 1580, y: 0 } }
    expect(gridAlignMoves([edge], 'left', grid, slide)).toEqual([{ id: 'edge', x: 1550, y: 0 }])
  })

  it('shows a ghost for each object that moves, and no one line', () => {
    expect(gridAlignPreview([off, heat], 'left', grid, slide)).toEqual({ ghosts: [{ id: 'off', box: { ...off.box, x: 150 } }], line: null })
  })

  it('works as the selection when distributing or stacking', () => {
    expect(distributeMoves([heat, rail, solar], 'across', null, 'grid', 'solar', slide)).toEqual(
      distributeMoves([heat, rail, solar], 'across', null, 'selection', 'solar', slide),
    )
    expect(stackMoves([rail, heat, solar], 'across', 'grid', 'solar', slide)).toEqual(stackMoves([rail, heat, solar], 'across', 'selection', 'solar', slide))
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
