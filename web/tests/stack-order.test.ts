import { describe, expect, it } from 'vitest'
import { paintingOrder, stackOrder } from '../app/lib/objects'

// The object stack comes from the server front first (D1740); a page paints back to front, so that what lies in front
// is drawn last and lies on top.
const objects = { front: { id: 'front' }, middle: { id: 'middle' }, back: { id: 'back' } }
const stack = ['front', 'middle', 'back']

describe('the object stack in the web', () => {
  it('paints back to front, so what lies in front is drawn last', () => {
    expect(paintingOrder(stack, objects).map((o) => o.id)).toEqual(['back', 'middle', 'front'])
  })

  it('steps and reads front first, as the stack is', () => {
    expect(stackOrder(stack, objects).map((o) => o.id)).toEqual(['front', 'middle', 'back'])
  })

  it('leaves out what it does not hold (yet), and has nothing for a stack it was not told of', () => {
    expect(paintingOrder(['new', ...stack], objects).map((o) => o.id)).toEqual(['back', 'middle', 'front'])
    expect(paintingOrder(undefined, objects)).toEqual([])
  })
})
