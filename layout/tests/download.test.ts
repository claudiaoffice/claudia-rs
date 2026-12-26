// The download of the test fixtures: what is tried again, how often, and what is not. No network, no real waiting.
import { describe, expect, it } from 'vitest'
import { download } from './download'

const URL = 'https://fonts.example/Inter.ttf'
const BYTES = new Uint8Array([0, 1, 0, 0])
const ok = () => new Response(BYTES)
const status = (code: number) => () => new Response('no', { status: code })
const unreachable = () => {
  throw new TypeError('fetch failed')
}
/** An answer whose connection breaks while its body is read. */
const brokenOff = () =>
  new Response(new ReadableStream({ start: (body) => body.error(new TypeError('terminated')) }))

/** A server that gives these answers in turn, the last one again and again; and the waits between the tries. */
function server(...answers: (() => Response)[]) {
  const waits: number[] = []
  let asked = 0
  const fetch = async () => answers[Math.min(asked++, answers.length - 1)]!()
  const wait = async (ms: number) => void waits.push(ms)
  return { tools: { fetch, wait }, waits, asked: () => asked }
}

describe('downloading a test fixture', () => {
  it('asks once when the answer is good', async () => {
    const { tools, waits, asked } = server(ok)
    expect(await download(URL, tools)).toEqual(BYTES)
    expect([asked(), waits]).toEqual([1, []])
  })

  it.each([
    ['HTTP 503', status(503)],
    ['HTTP 500', status(500)],
    ['HTTP 429', status(429)],
    ['HTTP 408', status(408)],
    ['no connection', unreachable],
    ['a connection that breaks off', brokenOff],
  ])('tries again after %s', async (_, failure) => {
    const { tools, waits, asked } = server(failure, ok)
    expect(await download(URL, tools)).toEqual(BYTES)
    expect([asked(), waits]).toEqual([2, [1000]])
  })

  it('gives up after four tries, waiting longer each time, and says why', async () => {
    const { tools, waits, asked } = server(status(503))
    await expect(download(URL, tools)).rejects.toThrow(`cannot fetch the test fixture ${URL}: HTTP 503 (tried 4 times)`)
    expect([asked(), waits]).toEqual([4, [1000, 2000, 4000]])
  })

  it('says why when there was no connection at all', async () => {
    const { tools } = server(unreachable)
    await expect(download(URL, tools)).rejects.toThrow(`${URL}: TypeError: fetch failed (tried 4 times)`)
  })

  it('does not ask again for a file that is not there', async () => {
    const { tools, waits, asked } = server(status(404), ok)
    await expect(download(URL, tools)).rejects.toThrow(`cannot fetch the test fixture ${URL}: HTTP 404`)
    expect([asked(), waits]).toEqual([1, []])
  })
})
