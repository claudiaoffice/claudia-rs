import { describe, expect, it } from 'vitest'
import { REFRESH_MS, keepRefreshing } from '~/lib/listing-refresh'

/** A page and a clock the test moves by hand, and every refresh asked for. */
function shown() {
  const seen = { visibilityState: 'visible' }
  let changed: (() => void) | null = null
  let tick: (() => void) | null = null
  let ms = 0
  const asked: { end: () => void; fail: () => void }[] = []
  const stop = keepRefreshing(
    () => new Promise<void>((end, fail) => asked.push({ end, fail: () => fail(new Error('offline')) })),
    {
      get visibilityState() {
        return seen.visibilityState
      },
      addEventListener: (_, listener) => (changed = listener),
      removeEventListener: () => (changed = null),
    },
    (each, wait) => {
      tick = each
      ms = wait
      return () => (tick = null)
    },
  )
  const show = (state: string) => {
    seen.visibilityState = state
    changed?.()
  }
  return { asked, stop, show, tick: () => tick?.(), every: () => ms }
}

describe('keeping the list of documents up to date', () => {
  it('asks again and again, one at a time, also after one failed', async () => {
    const page = shown()
    expect(page.every()).toBe(REFRESH_MS)
    page.tick()
    page.tick()
    expect(page.asked).toHaveLength(1)
    page.asked[0]!.fail()
    await Promise.resolve()
    page.tick()
    expect(page.asked).toHaveLength(2)
    page.asked[1]!.end()
    await Promise.resolve()
    page.tick()
    expect(page.asked).toHaveLength(3)
  })

  it('asks nothing while nobody sees the page, and at once when it is seen again', () => {
    const page = shown()
    page.show('hidden')
    page.tick()
    expect(page.asked).toHaveLength(0)
    page.show('visible')
    expect(page.asked).toHaveLength(1)
  })

  it('stops with the page', () => {
    const page = shown()
    page.stop()
    page.tick()
    page.show('visible')
    expect(page.asked).toHaveLength(0)
  })
})
