import { describe, expect, it } from 'vitest'
import { createPanelStack, STACK_SHIFT } from '~/lib/floating-panels'

describe('the floating panels of a window (D1120)', () => {
  it('opens one panel in the common place, not moved', () => {
    const stack = createPanelStack()
    stack.front('scrapbook')
    expect(stack.shift('scrapbook')).toBe(0)
    expect(stack.onTop('scrapbook')).toBe(true)
  })

  it('puts the one opened last on top, moved 24 px left and down', () => {
    const stack = createPanelStack()
    stack.front('scrapbook')
    stack.front('search')
    expect(STACK_SHIFT).toBe(24)
    expect(stack.shift('search')).toBe(24)
    expect(stack.shift('scrapbook')).toBe(0)
    expect(stack.layer('search')).toBeGreaterThan(stack.layer('scrapbook'))
  })

  it('brings the one underneath forward when it is touched or opened again', () => {
    const stack = createPanelStack()
    stack.front('scrapbook')
    stack.front('search')
    stack.front('scrapbook')
    expect(stack.onTop('scrapbook')).toBe(true)
    expect(stack.shift('scrapbook')).toBe(24)
    expect(stack.shift('search')).toBe(0)
  })

  it('lets the other sit alone in the common place when one closes', () => {
    const stack = createPanelStack()
    stack.front('scrapbook')
    stack.front('search')
    stack.close('scrapbook')
    expect(stack.shift('search')).toBe(0)
    expect(stack.onTop('search')).toBe(true)
    stack.close('scrapbook') // closing twice changes nothing
    expect(stack.order).toEqual(['search'])
  })
})
