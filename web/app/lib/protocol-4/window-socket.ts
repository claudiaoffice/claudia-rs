// The window's WebSocket to its device, speaking protocol 4 (doc/protocol/protocol-4.md, Taiga #1048). The framing is
// protocol 3's (D3005): `hello` first, one answer per request, events pushed before the answer they belong to. What a
// method takes and answers, and what an event carries, are the generated types of the schema (D3014, D3015).
import { ProtocolError, type SocketLike } from '../protocol'
import type { Events, Hello, Methods, Welcome } from '../protocol-4.generated'
import { translate as t } from '../i18n'

export type MethodName = keyof Methods
export type EventName = keyof Events
export type Params<M extends MethodName> = Methods[M]['params']
export type Answer<M extends MethodName> = Methods[M]['result']
export type EventListener<E extends EventName> = (data: Events[E]) => void
export type CloseListener = (code: number, requested: boolean) => void

/** Every event protocol 4 has, so that a name off the wire is known for one. Typed by `Events`: an event the schema
 *  gains fails the type check here until it is listed. An event a newer device sends (a minor version, D3006) is
 *  dropped, as no listener here knows it. */
const EVENT_NAMES: Record<EventName, true> = {
  command: true,
  history: true,
  checkpoint: true,
  chat: true,
  joined: true,
  left: true,
  switched: true,
  rebuilt: true,
  waiting: true,
  released: true,
  offline_branch: true,
  ephemeral: true,
  text: true,
  proposals: true,
  page: true,
  language: true,
  named: true,
  connected: true,
  other_waited: true,
}

function isEventName(name: unknown): name is EventName {
  return typeof name === 'string' && Object.hasOwn(EVENT_NAMES, name)
}

/** The window socket closed, before the answer came: `closeCode` says why (protocol 3's close codes, D3005). */
export class WindowClosed extends ProtocolError {
  constructor(public closeCode: number | null) {
    super('closed', closeCode === null ? t('not connected') : t('the connection closed ({code})', { code: closeCode }))
  }
}

/** What the session needs of a window socket; the tests' scripted device stands in for the browser's WebSocket below
 *  it, so this is the one implementation. */
export interface WindowSocketOptions {
  url: string
  hello: Hello
  socket?: (url: string) => SocketLike
}

interface Waiting {
  resolve: (value: unknown) => void
  reject: (error: ProtocolError) => void
}

type Listeners = { [E in EventName]?: EventListener<E>[] }

export class WindowSocket {
  private socket: SocketLike | null = null
  private nextId = 1
  private waiting = new Map<number, Waiting>()
  private listeners: Listeners = {}
  private closeListeners: CloseListener[] = []
  private requestedClose = false
  private closed = false

  constructor(private options: WindowSocketOptions) {}

  /** Listen to one event; the data is typed by the event's name. */
  on<E extends EventName>(name: E, listener: EventListener<E>): void {
    const list: EventListener<E>[] = this.listeners[name] ?? []
    list.push(listener)
    this.listeners[name] = list as Listeners[E]
  }

  onClose(listener: CloseListener): void {
    this.closeListeners.push(listener)
  }

  /** Open the socket and say hello; resolves with the welcome, rejects with the refusal or the close. */
  connect(): Promise<Welcome> {
    const make = this.options.socket ?? ((url: string) => new WebSocket(url) as unknown as SocketLike)
    const socket = (this.socket = make(this.options.url))
    return new Promise<Welcome>((resolve, reject) => {
      socket.onopen = () => this.send(1, 'hello', this.options.hello, { resolve: (w) => resolve(w as Welcome), reject })
      this.nextId = 2
      socket.onmessage = (event) => this.receive(String(event.data))
      socket.onclose = (event) => this.lost(event.code, reject)
    })
  }

  request<M extends MethodName>(method: M, params: Params<M>): Promise<Answer<M>> {
    if (!this.socket || this.closed) return Promise.reject(new WindowClosed(null))
    const id = this.nextId++
    return new Promise<Answer<M>>((resolve, reject) =>
      this.send(id, method, params, { resolve: (answer) => resolve(answer as Answer<M>), reject }),
    )
  }

  close(): void {
    this.requestedClose = true
    this.socket?.close(1000)
  }

  private send(id: number, method: string, params: unknown, waiting: Waiting) {
    this.waiting.set(id, waiting)
    this.socket?.send(JSON.stringify({ id, method, params }))
  }

  private lost(code: number, rejectHello: (error: ProtocolError) => void) {
    this.closed = true
    const error = new WindowClosed(code)
    rejectHello(error) // no effect once the welcome came
    for (const waiting of this.waiting.values()) waiting.reject(error)
    this.waiting.clear()
    for (const listener of this.closeListeners) listener(code, this.requestedClose)
  }

  private receive(text: string) {
    const frame = parsed(text)
    if (!frame) return
    if ('event' in frame) {
      if (isEventName(frame.event) && 'data' in frame) this.dispatch(frame.event, frame.data)
      return
    }
    const waiting = typeof frame.id === 'number' ? this.waiting.get(frame.id) : undefined
    if (!waiting) return
    this.waiting.delete(frame.id as number)
    if (frame.ok === true) waiting.resolve(frame.result)
    else waiting.reject(new ProtocolError(frame.error?.code ?? 'internal', frame.error?.message ?? t('request failed')))
  }

  /** The one place a frame's data is taken for its event's type: the device writes it from the same schema's Rust
   *  types (D3014), so it is checked there, not again here. */
  private dispatch<E extends EventName>(name: E, data: unknown) {
    for (const listener of this.listeners[name] ?? []) (listener as EventListener<E>)(data as Events[E])
  }
}

/** A frame as it came off the wire, before anything knows its event or its method. */
interface Frame {
  id?: unknown
  ok?: unknown
  result?: unknown
  error?: { code?: string; message?: string }
  event?: unknown
  data?: unknown
}

function parsed(text: string): Frame | null {
  try {
    const frame: unknown = JSON.parse(text)
    return typeof frame === 'object' && frame !== null ? frame : null
  } catch {
    return null
  }
}
