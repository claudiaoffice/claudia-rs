// Fetch a test fixture, and try again when the server or the connection failed for the moment: a single HTTP 503 from
// GitHub otherwise fails the whole run before any test ran.

/** The waits before the second, third and fourth try. */
const WAITS_MS = [1000, 2000, 4000]
/** How long one try may take. */
const TRY_MS = 30_000

/** What a download needs from outside; the tests put their own in place. */
export interface Tools {
  fetch: (url: string, init: { signal: AbortSignal }) => Promise<Response>
  wait: (ms: number) => Promise<void>
}
const REAL: Tools = { fetch, wait: (ms) => new Promise((done) => setTimeout(done, ms)) }

/** Whether the same request may well be answered later: a timeout, too many requests, or a fault of the server. */
const passes = (status: number) => status === 408 || status === 429 || status >= 500

/** The bytes at `url`. */
export async function download(url: string, { fetch, wait }: Tools = REAL): Promise<Uint8Array> {
  for (let tried = 1; ; tried++) {
    let why: string
    let again = true
    try {
      const answer = await fetch(url, { signal: AbortSignal.timeout(TRY_MS) })
      if (answer.ok) return new Uint8Array(await answer.arrayBuffer())
      why = `HTTP ${answer.status}`
      again = passes(answer.status)
    } catch (error) {
      why = String(error)
    }
    const pause = WAITS_MS[tried - 1]
    if (!again) throw new Error(`cannot fetch the test fixture ${url}: ${why}`)
    if (pause === undefined) throw new Error(`cannot fetch the test fixture ${url}: ${why} (tried ${tried} times)`)
    await wait(pause)
  }
}
