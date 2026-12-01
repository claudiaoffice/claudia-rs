import { describe, expect, it } from 'vitest'
import { childIn, drawnObjects, intoGroupPlane, outermost, outOfGroup, pagePlace, turns } from '~/lib/groups'

const box = (id: string, anchor: object, extra: object = {}) => ({ id, kind: 'text', w: 200, h: 100, rotation: 0, anchor, ...extra }) as any

const state = {
  objects: {
    g1: box('g1', { kind: 'slide', holder: 's1', x: 100, y: 100 }, { kind: 'group', w: 500, h: 300 }),
    head: box('head', { kind: 'group', holder: 'g1', x: 300, y: 200 }),
    body: box('body', { kind: 'group', holder: 'g1', x: 0, y: 0 }, { rotation: 10 }),
    arm: box('arm', { kind: 'slide', holder: 's1', x: 50, y: 50 }),
  },
  order: { s1: ['g1', 'arm'], g1: ['head', 'body'] },
}

describe('a group on a page (D1746)', () => {
  it('draws its members where they lie on the slide, back to front, and not itself', () => {
    const drawn = drawnObjects(state as any, 's1')
    expect(drawn.map((o) => [o.id, o.anchor.x, o.anchor.y, o.rotation])).toEqual([
      ['arm', 50, 50, 0],
      ['body', 100, 100, 10],
      ['head', 400, 300, 0],
    ])
    expect(drawn.every((o) => o.anchor.kind === 'slide')).toBe(true)
  })
  it('turns its members about its centre, with their own angle added', () => {
    const drawn = drawnObjects(state as any, 's1', { g1: 90 })
    const head = drawn.find((o) => o.id === 'head')!
    // head's centre (500, 350) turns a quarter about the group's centre (350, 250) to (250, 400)
    expect([head.anchor.x + 100, head.anchor.y + 50, head.rotation]).toEqual([250, 400, 90])
    expect(drawn.find((o) => o.id === 'body')!.rotation).toBe(100)
  })
  it('says which group a press on a member selects', () => {
    expect(outermost(state.objects as any, 'head')).toBe('g1')
    expect(outermost(state.objects as any, 'arm')).toBe('arm')
  })
  it('turns only when everything in it does (D1748)', () => {
    expect(turns(state as any, 'g1')).toBe(true)
    const withTable = { ...state, objects: { ...state.objects, body: { ...state.objects.body, kind: 'table' } } }
    expect(turns(withTable as any, 'g1')).toBe(false)
  })
  it('puts back a member of an upright group at its own corner', () => {
    expect(outOfGroup({ x: 10, y: 20, w: 100, h: 50 }, 0, { x: 100, y: 100, w: 300, h: 200 }, 0)).toEqual({ x: 110, y: 120, rotation: 0 })
  })
})

describe('a member on the page and in its group (D1746)', () => {
  it('says where a member lies on the page, and back in its group', () => {
    const turned = { ...state, objects: { ...state.objects, g1: { ...state.objects.g1, rotation: 90 } } }
    const head = pagePlace(turned as any, 'head')!
    expect([head.x + 100, head.y + 50, head.rotation]).toEqual([250, 400, 90])
    expect(intoGroupPlane(turned as any, 'head', head, head.rotation)).toEqual({ x: 300, y: 200, rotation: 0 })
    expect(pagePlace(state as any, 'arm')).toEqual({ x: 50, y: 50, w: 200, h: 100, rotation: 0 })
  })
  it('finds the member of a group an object is, or lies in', () => {
    expect(childIn(state.objects as any, 'g1', 'head')).toBe('head')
    expect(childIn(state.objects as any, 'g1', 'arm')).toBeNull()
  })
})
