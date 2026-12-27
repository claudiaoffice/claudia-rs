// The window's WebSocket to its device, speaking protocol 4 (doc/protocol/protocol-4.md, Taiga #1048): `hello` first,
// then typed requests and events by name, over `framing.ts`. What a method takes and answers, and what an event
// carries, are the generated types of the schema (D3014, D3015).
import { Framing, Refused, type SocketLike } from './framing'
import type { Events, Hello, Methods, Welcome } from '../protocol-4.generated'
import { translate as t } from '../i18n'

/** A method of protocol 4's table. */
export type MethodName = keyof Methods
/** An event of protocol 4. */
export type EventName = keyof Events
/** What a method takes. */
export type Params<M extends MethodName> = Methods[M]['params']
/** What a method answers. */
export type Answer<M extends MethodName> = Methods[M]['result']
/** Listens to one event, with its data typed by the event's name. */
export type EventListener<E extends EventName> = (data: Events[E]) => void
/** Told when the window socket closes: the close code, and whether the window asked for the close. */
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
  previews: true,
  held: true,
  people: true,
  roster_changed: true,
  out: true,
}

function isEventName(name: unknown): name is EventName {
  return typeof name === 'string' && Object.hasOwn(EVENT_NAMES, name)
}

/** The window socket closed, or was abandoned, before the answer came: `closeCode` says why (protocol 3's close
 *  codes, D3005); `null` for a socket that was never open, or was given up. */
export class WindowClosed extends Refused {
  constructor(public closeCode: number | null) {
    super('closed', closeCode === null ? t('not connected') : t("the window's socket closed ({code})", { code: closeCode }))
  }
}

/** Where a window socket connects, the hello it says, and, for the tests' scripted device, the socket below it. */
export interface WindowSocketOptions {
  url: string
  hello: Hello
  socket?: (url: string) => SocketLike
}

type Listeners = { [E in EventName]?: EventListener<E>[] }

/** The window's WebSocket to its device on protocol 4 (the vocabulary's window socket): the hello, typed requests,
 *  events by name, close listeners. Once closed or abandoned, it takes no frame more. */
export class WindowSocket {
  private socket: SocketLike | null = null
  private framing: Framing | null = null
  private rejectHello: ((error: Refused) => void) | null = null
  private listeners: Listeners = {}
  private closeListeners: CloseListener[] = []
  private requestedClose = false
  private closed = false
  private helloSent: () => void = () => {}
  /** Resolves when the socket opened and the hello went out; never, for a socket that closes before it opens. */
  readonly sentHello: Promise<void> = new Promise((resolve) => (this.helloSent = resolve))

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
    const framing = (this.framing = new Framing(
      (text) => socket.send(text),
      (name, frame) => {
        if (isEventName(name) && 'data' in frame) this.dispatch(name, frame.data)
      },
    ))
    return new Promise<Welcome>((resolve, reject) => {
      this.rejectHello = reject
      socket.onopen = () => {
        framing.request('hello', this.options.hello).then((welcome) => resolve(welcome as Welcome), reject)
        this.helloSent()
      }
      socket.onmessage = (event) => {
        if (!this.closed) framing.receive(String(event.data))
      }
      socket.onclose = (event) => this.lost(event.code)
    })
  }

  request<M extends MethodName>(method: M, params: Params<M>): Promise<Answer<M>> {
    if (!this.framing || this.closed) return Promise.reject(new WindowClosed(null))
    return this.framing.request(method, params) as Promise<Answer<M>>
  }

  /** Close the socket, as the window asks: its close listeners hear `requested`. */
  close(): void {
    this.requestedClose = true
    this.socket?.close(1000)
  }

  /** Give the socket up at once, for an attempt that took too long: the hello and every request waiting are refused
   *  now, nothing it receives or reports later counts, and its close is asked for without waiting for it. A device
   *  that is stuck may never finish closing. Close listeners are not told. */
  abandon(): void {
    const socket = this.socket
    this.fail(new WindowClosed(null))
    if (!socket) return
    socket.onmessage = null
    socket.onclose = null
    socket.close(1000)
  }

  private lost(code: number) {
    if (this.closed) return
    this.fail(new WindowClosed(code))
    for (const listener of this.closeListeners) listener(code, this.requestedClose)
  }

  private fail(error: WindowClosed) {
    this.closed = true
    this.rejectHello?.(error) // no effect once the welcome came
    this.framing?.failAll(error)
  }

  /** The one place a frame's data is taken for its event's type: the device writes it from the same schema's Rust
   *  types (D3014), so it is checked there, not again here. */
  private dispatch<E extends EventName>(name: E, data: unknown) {
    for (const listener of this.listeners[name] ?? []) (listener as EventListener<E>)(data as Events[E])
  }
}
