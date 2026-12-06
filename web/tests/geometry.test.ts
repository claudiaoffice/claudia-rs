import { describe, expect, it } from 'vitest'
import {
  GRID_SIZE,
  SLIDE_H,
  SLIDE_W,
  besideRect,
  centredScroll,
  fitScale,
  insertFrame,
  moveFrame,
  nudgeOf,
  resizeFrame,
  toSlide,
  type Frame,
} from '~/lib/geometry'

describe('fitScale', () => {
  it('fits the 16:9 slide into the space left, with a margin', () => {
    expect(fitScale({ w: 1632, h: 932 }, 16)).toBe(1)
    expect(fitScale({ w: 816, h: 2000 }, 8)).toBeCloseTo(0.5)
    expect(fitScale({ w: 5000, h: 466 }, 8)).toBeCloseTo(0.5)
  })
  it('never gives zero or a negative scale, however small the window is', () => {
    expect(fitScale({ w: 0, h: 0 }, 16)).toBeGreaterThan(0)
    expect(fitScale({ w: 10, h: 10 }, 16)).toBeGreaterThan(0)
  })
})

describe('toSlide', () => {
  it('turns a point on the screen into slide units', () => {
    const where = { left: 100, top: 50 }
    expect(toSlide(300, 150, where, 0.5)).toEqual({ x: 400, y: 200 })
  })
})

describe('moveFrame', () => {
  const start: Frame = { x: 100, y: 100, w: 400, h: 200 }
  it('moves by the distance, in whole units', () => {
    expect(moveFrame(start, 10.4, -20.6)).toEqual({ x: 110, y: 79, w: 400, h: 200 })
  })
  it('keeps the object on the slide', () => {
    expect(moveFrame(start, -500, -500)).toEqual({ x: 0, y: 0, w: 400, h: 200 })
    expect(moveFrame(start, 5000, 5000)).toEqual({ x: SLIDE_W - 400, y: SLIDE_H - 200, w: 400, h: 200 })
  })
})

describe('moveFrame snapping to the grid', () => {
  const start: Frame = { x: 103, y: 97, w: 400, h: 200 }
  it('leaves the frame alone without a grid', () => {
    expect(moveFrame(start, 12, 8)).toEqual({ x: 115, y: 105, w: 400, h: 200 })
  })
  it('rounds the moved position to the nearest grid line when one is given', () => {
    expect(moveFrame(start, 12, 8, GRID_SIZE)).toEqual({ x: 100, y: 100, w: 400, h: 200 })
  })
  it('still keeps the object on the slide after snapping', () => {
    expect(moveFrame(start, -5000, -5000, GRID_SIZE)).toEqual({ x: 0, y: 0, w: 400, h: 200 })
  })
})

describe('resizeFrame without a fixed shape', () => {
  const start: Frame = { x: 100, y: 100, w: 400, h: 200 }
  it('drags the south-east corner and leaves the north-west one where it is', () => {
    expect(resizeFrame(start, 'se', 50, 30, null)).toEqual({ x: 100, y: 100, w: 450, h: 230 })
  })
  it('drags the north-west corner and leaves the south-east one where it is', () => {
    expect(resizeFrame(start, 'nw', 40, 20, null)).toEqual({ x: 140, y: 120, w: 360, h: 180 })
  })
  it('an edge changes one dimension only', () => {
    expect(resizeFrame(start, 'e', 60, 99, null)).toEqual({ x: 100, y: 100, w: 460, h: 200 })
    expect(resizeFrame(start, 'n', 99, -40, null)).toEqual({ x: 100, y: 60, w: 400, h: 240 })
    expect(resizeFrame(start, 'w', -30, 0, null)).toEqual({ x: 70, y: 100, w: 430, h: 200 })
    expect(resizeFrame(start, 's', 0, 25, null)).toEqual({ x: 100, y: 100, w: 400, h: 225 })
  })
  it('does not shrink below the least size, and the opposite edge stays put', () => {
    expect(resizeFrame(start, 'se', -1000, -1000, null)).toEqual({ x: 100, y: 100, w: 20, h: 20 })
    expect(resizeFrame(start, 'nw', 1000, 1000, null)).toEqual({ x: 480, y: 280, w: 20, h: 20 })
  })
  // B6: composes measures its frames on the page, in fractions of a pixel; the server takes whole units only
  describe('a frame measured in fractions of a pixel', () => {
    const measured: Frame = { x: 236.5, y: 40.25, w: 260.1875, h: 100.4 }
    const whole = (f: Frame) => Number.isInteger(f.w) && Number.isInteger(f.h)
    it.each(['se', 'e', 's', 'nw', 'w', 'n', 'ne', 'sw'] as const)('the %s handle gives a whole width and height', (handle) => {
      expect(whole(resizeFrame(measured, handle, 40.3, 20.7, null, null, { w: 2000, h: 2000 }))).toBe(true)
    })
    it('the edge that is not dragged stays exactly where it was', () => {
      const se = resizeFrame(measured, 'se', 40, 20, null, null, { w: 2000, h: 2000 })
      expect([se.x, se.y]).toEqual([236.5, 40.25])
      const nw = resizeFrame(measured, 'nw', -40, -20, null, null, { w: 2000, h: 2000 })
      expect(nw.x + nw.w).toBeCloseTo(measured.x + measured.w, 0)
      expect(nw.y + nw.h).toBeCloseTo(measured.y + measured.h, 0)
    })
    it('keeps the least size in whole units', () => {
      expect(resizeFrame(measured, 'se', -1000, -1000, null, null, { w: 2000, h: 2000 })).toMatchObject({ w: 20, h: 20 })
    })
    it('with proportions to keep, too', () => {
      expect(whole(resizeFrame(measured, 'se', 40.3, 20.7, 2.5, null, { w: 2000, h: 2000 }))).toBe(true)
    })
  })
  it('does not leave the slide', () => {
    expect(resizeFrame(start, 'se', 5000, 5000, null)).toEqual({ x: 100, y: 100, w: SLIDE_W - 100, h: SLIDE_H - 100 })
    expect(resizeFrame(start, 'nw', -5000, -5000, null)).toEqual({ x: 0, y: 0, w: 500, h: 300 })
  })
})

describe('resizeFrame snapping to the grid, without a fixed shape', () => {
  const start: Frame = { x: 100, y: 100, w: 400, h: 200 }
  it('snaps the dragged corner to the nearest grid line; the opposite one stays exactly put', () => {
    expect(resizeFrame(start, 'se', 42, 18, null, GRID_SIZE)).toEqual({ x: 100, y: 100, w: 450, h: 200 })
  })
  it('snaps an edge the same way', () => {
    expect(resizeFrame(start, 'e', 42, 0, null, GRID_SIZE)).toEqual({ x: 100, y: 100, w: 450, h: 200 })
  })
  it('still respects the least size and the slide after snapping', () => {
    expect(resizeFrame(start, 'se', -1000, -1000, null, GRID_SIZE)).toEqual({ x: 100, y: 100, w: 20, h: 20 })
  })
})

describe('resizeFrame snapping to the grid, with a fixed shape', () => {
  it('snaps the dominant dimension and derives the other one from the aspect, exactly', () => {
    const circle: Frame = { x: 200, y: 200, w: 200, h: 200 }
    const frame = resizeFrame(circle, 'se', 42, 18, 1, GRID_SIZE)
    expect(frame).toEqual({ x: 200, y: 200, w: 250, h: 250 })
  })
  it('keeps the proportions within one unit for a non-square aspect too', () => {
    const start: Frame = { x: 100, y: 100, w: 300, h: 150 }
    const frame = resizeFrame(start, 'se', 42, 10, 2, GRID_SIZE)
    expect(Math.abs(frame.w - frame.h * 2)).toBeLessThanOrEqual(1)
  })
})

describe('resizeFrame with a fixed shape (a circle: width / height = 1)', () => {
  const circle: Frame = { x: 200, y: 200, w: 200, h: 200 }
  it('keeps the proportions, following the bigger change', () => {
    expect(resizeFrame(circle, 'se', 50, 10, 1)).toEqual({ x: 200, y: 200, w: 250, h: 250 })
    expect(resizeFrame(circle, 'se', 10, 60, 1)).toEqual({ x: 200, y: 200, w: 260, h: 260 })
  })
  it('keeps the opposite corner fixed from every corner', () => {
    expect(resizeFrame(circle, 'nw', -40, -40, 1)).toEqual({ x: 160, y: 160, w: 240, h: 240 })
    expect(resizeFrame(circle, 'ne', 40, -40, 1)).toEqual({ x: 200, y: 160, w: 240, h: 240 })
    expect(resizeFrame(circle, 'sw', -40, 40, 1)).toEqual({ x: 160, y: 200, w: 240, h: 240 })
  })
  it('stays within the least size and the slide, still in proportion', () => {
    expect(resizeFrame(circle, 'se', -1000, -1000, 1)).toEqual({ x: 200, y: 200, w: 20, h: 20 })
    const big = resizeFrame(circle, 'se', 5000, 5000, 1)
    expect(big.w).toBe(big.h)
    expect(big.x + big.w).toBeLessThanOrEqual(SLIDE_W)
    expect(big.y + big.h).toBeLessThanOrEqual(SLIDE_H)
  })
  it('gives sizes the server accepts for any proportion (within one unit)', () => {
    for (const aspect of [0.5, 0.75, 1, 1.5, 2]) {
      const frame = resizeFrame({ x: 100, y: 100, w: 300, h: Math.round(300 / aspect) }, 'se', 37, 11, aspect)
      expect(Math.abs(frame.w - frame.h * aspect)).toBeLessThanOrEqual(1)
    }
  })
})

describe('insertFrame', () => {
  it('puts a text box near the top left and a shape near the middle', () => {
    expect(insertFrame('text', null, 0)).toEqual({ x: 160, y: 120, w: 640, h: 140 })
    const shape = insertFrame('shape', null, 0)
    expect(shape.x + shape.w / 2).toBeCloseTo(SLIDE_W / 2, -1)
  })
  it('gives a shape with fixed proportions a size that has them', () => {
    const circle = insertFrame('shape', 1, 0)
    expect(circle.w).toBe(circle.h)
  })
  it('sizes an image by its own aspect, the same way as a shape with fixed proportions', () => {
    const wide = insertFrame('image', 2, 0)
    expect(wide.w).toBe(wide.h * 2)
  })
  it('gives a new container the 420 × 240 it may take at most, as in the other apps (D1333)', () => {
    const box = insertFrame('container', null, 0)
    expect([box.w, box.h]).toEqual([420, 240])
    expect(box.x + box.w / 2).toBeCloseTo(SLIDE_W / 2, -1)
  })
  it('shifts the next ones a little so that they do not hide each other, and stays on the slide', () => {
    const [a, b] = [insertFrame('text', null, 0), insertFrame('text', null, 1)]
    expect(b.x).toBeGreaterThan(a.x)
    for (let i = 0; i < 200; i++) {
      const f = insertFrame('shape', null, i)
      expect(f.x).toBeGreaterThanOrEqual(0)
      expect(f.y).toBeGreaterThanOrEqual(0)
      expect(f.x + f.w).toBeLessThanOrEqual(SLIDE_W)
      expect(f.y + f.h).toBeLessThanOrEqual(SLIDE_H)
    }
  })
})

describe('besideRect: where the style popover opens for a selected object', () => {
  it('goes to the right of the object, top-aligned', () => {
    expect(besideRect({ left: 420, top: 425, right: 555 }, 360, 1280)).toEqual({ x: 567, y: 425 })
  })

  it('goes to the left when the right would leave the window', () => {
    expect(besideRect({ left: 700, top: 300, right: 1000 }, 360, 1280)).toEqual({ x: 328, y: 300 })
  })
})

describe('centredScroll', () => {
  it('leaves a line that is in sight where it is', () => {
    expect(centredScroll(100, 20, 50, 400, 30)).toBeNull()
  })
  it('puts a line below or above the view in the middle of what is drawn', () => {
    expect(centredScroll(1000, 20, 0, 430, 30)).toBe(810) // 1010 - 400 / 2
    expect(centredScroll(100, 20, 600, 430, 30)).toBe(0) // would be negative
  })
  it('counts a line half hidden under the header or the far edge as out of sight', () => {
    expect(centredScroll(40, 20, 50, 430, 30)).toBe(0)
    expect(centredScroll(440, 20, 50, 430, 30)).toBe(250)
  })
})

describe('insertFrame of a picture with its own size (the owner, 2026-11-19)', () => {
  it('is no bigger than the picture, and no bigger than 420 × 240', () => {
    expect(insertFrame('image', 2, 0, { width: 100, height: 50 })).toMatchObject({ w: 100, h: 50 })
    const big = insertFrame('image', 2, 0, { width: 4000, height: 2000 })
    expect(big.w).toBeLessThanOrEqual(420)
    expect(big.h).toBeLessThanOrEqual(240)
  })
  it('is unchanged without it', () => {
    expect(insertFrame('image', 2, 0)).toMatchObject({ w: 480, h: 240 })
  })
})

describe('nudgeOf', () => {
  const key = (k: string, mods: Partial<Record<'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey', boolean>> = {}) => ({
    key: k, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, ...mods,
  })
  it('moves by the step for an arrow, and by the fine step with Shift', () => {
    expect(nudgeOf(key('ArrowLeft'))).toEqual([-10, 0])
    expect(nudgeOf(key('ArrowDown', { shiftKey: true }))).toEqual([0, 1])
  })
  it('[must not break: E5.31] leaves an arrow with Ctrl, Cmd or Alt to the menus: Ctrl+Shift+↑ is Bring to Front (D2141)', () => {
    // The key risk: the object moves a pixel and Bring to Front or Send to Back runs as well
    expect(nudgeOf(key('ArrowUp', { ctrlKey: true, shiftKey: true }))).toBeNull()
    expect(nudgeOf(key('ArrowDown', { metaKey: true, shiftKey: true }))).toBeNull()
    expect(nudgeOf(key('ArrowUp', { altKey: true }))).toBeNull()
  })
  it('is nothing for any other key', () => {
    expect(nudgeOf(key('a'))).toBeNull()
  })
})
