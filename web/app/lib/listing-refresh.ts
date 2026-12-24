// The front page's list keeps up while it is shown (Taiga #1210): a file put into the working folder, or taken out of
// it, shows without a reload.

/** How often the list is asked for while the page is seen: the device itself looks at its folder every two seconds. */
export const REFRESH_MS = 3000

/** What of the page this needs: whether it is seen, and when that changes. */
export interface Page {
  readonly visibilityState: string
  addEventListener(type: 'visibilitychange', listener: () => void): void
  removeEventListener(type: 'visibilitychange', listener: () => void): void
}

/** Calls `refresh` every [`REFRESH_MS`] while `page` is seen, and at once when it is seen again; never twice at a time.
 *  Returns what stops it. */
export function keepRefreshing(
  refresh: () => Promise<void>,
  page: Page = document,
  every: (tick: () => void, ms: number) => () => void = (tick, ms) => {
    const timer = setInterval(tick, ms)
    return () => clearInterval(timer)
  },
): () => void {
  let running = false
  const tick = () => {
    if (running || page.visibilityState !== 'visible') return
    running = true
    const done = () => (running = false)
    refresh().then(done, done) // a list that could not be read stays as it is: the next time comes
  }
  const stop = every(tick, REFRESH_MS)
  page.addEventListener('visibilitychange', tick)
  return () => {
    stop()
    page.removeEventListener('visibilitychange', tick)
  }
}
