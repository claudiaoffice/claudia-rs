// A scripted device for the protocol 4 tests (Taiga #1048): a stand-in for the browser's WebSocket that records what
// the window sends and lets a test answer, refuse, push events and close, frame by frame, as `claudia` would.
import type { SocketLike } from '~/lib/protocol'
import type { Events, Hello, Welcome } from '~/lib/protocol-4.generated'

export const HELLO: Hello = { protocol: 4, user: 'Ana', password: '' }

export const WELCOME: Welcome = {
  protocol: 4,
  supported: [4],
  user: 'Ana',
  role: 'owner',
  doc: '000000000000004d-1',
  app: 'composes',
  branch: 'main',
  version: 'v1',
  id: 1,
  color: '#e6194b',
  locale: 'en',
  people: [{ id: 1, user: 'Ana', color: '#e6194b' }],
  presence: [],
  checkpoints: [],
  limits: { max_text: 32767 },
  created: false,
}

export class ScriptedSocket implements SocketLike {
  sent: { id: number; method: string; params: unknown }[] = []
  closedWith: number | undefined
  onopen: (() => void) | null = null
  onmessage: ((event: { data: unknown }) => void) | null = null
  onclose: ((event: { code: number }) => void) | null = null

  send(data: string) {
    this.sent.push(JSON.parse(data))
  }

  /** The window closes its socket; the browser reports the close at once. */
  close(code?: number) {
    this.closedWith = code
    this.onclose?.({ code: code ?? 1000 })
  }

  open() {
    this.onopen?.()
  }

  answer(id: number, result: unknown) {
    this.onmessage?.({ data: JSON.stringify({ id, ok: true, result }) })
  }

  refuse(id: number, code: string, message: string) {
    this.onmessage?.({ data: JSON.stringify({ id, ok: false, error: { code, message } }) })
  }

  push<E extends keyof Events>(event: E, data: Events[E]) {
    this.onmessage?.({ data: JSON.stringify({ event, data }) })
  }

  /** The device closes the window's socket, or the network loses it. */
  drop(code: number) {
    this.onclose?.({ code })
  }

  /** The last request sent with this method. */
  last(method: string) {
    return this.sent.filter((frame) => frame.method === method).at(-1)
  }
}
