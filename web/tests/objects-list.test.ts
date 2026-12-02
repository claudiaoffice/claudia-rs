import { describe, expect, it } from 'vitest'
import { listRows, movedRow, placeSaid, reordered, rowsHere } from '~/lib/objects-list'

const box = (id: string, anchor: object, extra: object = {}) => ({ id, kind: 'shape', w: 200, h: 100, rotation: 0, anchor, ...extra }) as any
const onSlide = { kind: 'slide', holder: 's1', x: 0, y: 0 }
const inG = { kind: 'group', holder: 'g1', x: 0, y: 0 }

const state = {
  objects: {
    front: box('front', onSlide),
    g1: box('g1', onSlide, { kind: 'group' }),
    head: box('head', inG),
    body: box('body', inG),
    far: box('far', onSlide),
    back: box('back', onSlide),
  },
  order: { s1: ['front', 'g1', 'far', 'back'], g1: ['head', 'body'] } as Record<string, string[]>,
}

describe('what lies at a spot (D1742)', () => {
  it('counts a group once, by any of its members, and lists front first', () => {
    expect(rowsHere(state as any, 's1', ['body', 'back', 'head', 'front'])).toEqual(['front', 'g1', 'back'])
  })
  it('inside a group counts its members, and nothing outside it', () => {
    expect(rowsHere(state as any, 'g1', ['back', 'body', 'head'])).toEqual(['head', 'body'])
  })
})

describe('the rows of the list', () => {
  it('a group is one row; opened, its members follow it a level deeper', () => {
    const shut = listRows(state as any, 's1', ['front', 'g1', 'back'], new Set())
    expect(shut.map((r) => [r.id, r.depth, r.stack])).toEqual([
      ['front', 0, 's1'],
      ['g1', 0, 's1'],
      ['back', 0, 's1'],
    ])
    expect(shut[1]!.group).toBe(true)
    const open = listRows(state as any, 's1', ['front', 'g1', 'back'], new Set(['g1']))
    expect(open.map((r) => [r.id, r.depth, r.stack])).toEqual([
      ['front', 0, 's1'],
      ['g1', 0, 's1'],
      ['head', 1, 'g1'],
      ['body', 1, 'g1'],
      ['back', 0, 's1'],
    ])
  })
})

describe('moving a row among the rows of its stack', () => {
  const rows = ['front', 'g1', 'back']
  it('lands before the row it is dropped on, or at the end', () => {
    expect(movedRow(rows, 'back', 0)).toEqual(['back', 'front', 'g1'])
    expect(movedRow(rows, 'front', 3)).toEqual(['g1', 'back', 'front'])
    expect(movedRow(rows, 'front', 2)).toEqual(['g1', 'front', 'back'])
    expect(movedRow(rows, 'g1', 1)).toEqual(rows)
  })
  it('only the places of the rows shown are used, a held one keeps its own (as the server does)', () => {
    // "far" is not at the spot: it keeps the third place of four
    expect(reordered(state.order.s1, ['back', 'front', 'g1'])).toEqual(['back', 'front', 'far', 'g1'])
    expect(reordered(state.order.s1, ['back', 'front', 'g1'], ['g1'])).toEqual(['back', 'g1', 'far', 'front'])
  })
})

describe('what is said after a move (D1744, 4.1.3)', () => {
  const t = (msgid: string, params: Record<string, string | number> = {}) => msgid.replace(/\{(\w+)\}/g, (_, k) => String(params[k]))
  it('names the row moved and counts its place from the front, from 1', () => {
    expect(placeSaid(t, { place: 0, of: 3 }, 'Middle')).toBe('Middle, 1 of 3 from the front')
    expect(placeSaid(t, { place: 2, of: 3 }, 'Back')).toBe('Back, 3 of 3 from the front')
  })
})

describe('the status line (D1740)', () => {
  const t = (msgid: string, params: Record<string, string | number> = {}) => msgid.replace(/\{(\w+)\}/g, (_, k) => String(params[k]))
  it('says where the selected object lies, counted from the front from 1', () => {
    expect(placeSaid(t, { place: 0, of: 3 })).toBe('1 of 3 from the front')
    expect(placeSaid(t, null)).toBe('')
  })
})
