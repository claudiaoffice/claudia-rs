// The wire protocol of a claudia server: JSON frames over one WebSocket per person and document.
//   -> {id, method, params}     <- {id, ok, result | error}     <- {event, data} (pushed)
// The first frame is `hello` with the name and password; the answer carries the welcome data.

import { translate as t } from './i18n'
import {
  COMPOSES_EVENTS,
  COMPUTES_EVENTS,
  CREATES_EVENTS,
  type ComposesMethods,
  type ComposesResults,
  type ComputesMethods,
  type ComputesResults,
  type CreatesMethods,
  type CreatesResults,
  type EventData as DeclaredEventData,
  PROTOCOL,
} from './protocol.generated'

export class ProtocolError extends Error {
  constructor(
    public code: string,
    message: string,
    /** For `too_many_tries`: the seconds the server asks the person to wait (D1266). */
    public retryAfter?: number,
  ) {
    super(message)
  }
}

export interface SocketLike {
  send(data: string): void
  close(code?: number): void
  onopen: (() => void) | null
  onmessage: ((event: { data: unknown }) => void) | null
  onclose: ((event: { code: number }) => void) | null
}

export interface Welcome {
  user: string
  role: 'owner' | 'editor' | 'viewer'
  doc: string
  app: string
  branch: string
  revision: string | null
  id: number
  color: string
  /** The locale the server negotiated for this connection (E5.7, D31): what was sent, or 'en' if nothing was, or
   *  what was sent could not be read as a locale tag. The server says its own messages and help in it (D322, D323). */
  locale: string
  people: { id: number; user: string; color: string }[]
  presence: { user: string; regions: Region[]; locked: boolean }[]
  checkpoints: { number: number; label: string; author: string | null }[]
  limits: { max_text: number }
  /** True if this very hello made the document (so its owner should now be given a recovery key). */
  created?: boolean
  /** The file this document was just made from (D438, D439): its name, format, whether it is kept inside, and what
   *  the document does not show, as loss codes. Only in the welcome of the hello that imported it. */
  imported?: { name: string; format: string; kept: boolean; losses: { kind: string; detail: string; count: number }[] }
  /** Every branch of the document's history: the active one and the ones a restore left behind (E3.8). */
  branches: BranchInfo[]
  /** A restore/switch proposal waiting for everybody's answer, if one is open right now (E3.7). */
  proposal: RestoreProposal | null
  /** One-time notice of what happened, while this person was away, to the branch they were on (E3.7). */
  returned: RestoreResolution | null
}

/** One branch of a document's history, as `branches` and a `Welcome` carry it. */
export type BranchInfo = Result<'branches'>[number]

/** A proposal to restore a checkpoint or switch the branch, open and waiting for answers (E3.7). */
export interface RestoreProposal {
  id: number
  kind: 'restore' | 'switch'
  by: string
  checkpoint: number | null
  branch: string | null
  label: string
  opened_at: number
  expires_at: number
  policy: 'consensus' | 'veto'
  group: string[]
  agreed: string[]
}

/** What became of a branch that stopped being active while somebody was away (the `Welcome.returned` notice). */
export interface RestoreResolution {
  by: string
  kind: 'restore' | 'switch'
  label: string
  agreed: string[]
}

export interface CellRef {
  row: number
  col: number
  sheet?: string | null
}
export interface CellsRegion {
  kind: 'cells'
  range: { first: CellRef; last: CellRef }
}
/** A stretch of one paragraph; an empty one is a caret. Offsets count characters (code points) as the server does. */
export interface TextRegion {
  kind: 'text'
  paragraph: string
  start: number
  end: number
}
/** The floating objects of a slide (creates) or a sheet (computes) that somebody has selected (and so holds).
 * Exactly one of `slide`/`sheet` is set, matching the app the region came from (each app sends only its own
 * shape, never both). */
export interface ObjectsRegion {
  kind: 'objects'
  /** The slide, sheet or paragraph the objects are on: one field in all three apps (E10.16, D177). */
  holder: string
  ids: string[]
}
export type Region = CellsRegion | TextRegion | ObjectsRegion

/** A value as it came off the wire (parsed JSON), before the code that knows its event or method reads it.
 *  Deliberately `any`, and the one place it is written: each reader knows the shape its event or method sends, and
 *  `unknown` would only move the same cast into every one of them. Anything else typed `any` is a lint error. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WireData = any

/** The name of a method of any app, as the server describes it (E3.2). */
export type MethodName = keyof ComputesMethods | keyof ComposesMethods | keyof CreatesMethods

/** The parameters of a method; where two apps differ (computes places an object on a sheet, creates on a slide),
 *  either app's. */
export type Params<M extends MethodName> =
  | (M extends keyof ComputesMethods ? ComputesMethods[M] : never)
  | (M extends keyof ComposesMethods ? ComposesMethods[M] : never)
  | (M extends keyof CreatesMethods ? CreatesMethods[M] : never)

/** The parameters of a method, as the rest of a request after its name: optional where none is required. */
export type ParamsOf<M extends MethodName> = Record<never, never> extends Params<M> ? [params?: Params<M>] : [params: Params<M>]

type CallOf = { [M in MethodName]: [method: M, ...ParamsOf<M>] }

/** A method with its parameters, as a request sends them: one of the server's methods, with parameters of the types
 *  it describes. The parameters may be left out where the method requires none. */
export type Call = CallOf[MethodName]

/** A method whose answer the server declares (D2161). */
export type DeclaredMethod = keyof ComputesResults | keyof ComposesResults | keyof CreatesResults

/** A request to a method whose answer the server does not declare yet: its caller says what it expects. */
export type UntypedCall = CallOf[Exclude<MethodName, DeclaredMethod>]

/** What a method answers: the shape the server declares (D2161), or untyped where it declares none. */
export type Result<M extends MethodName> = M extends DeclaredMethod
  ?
      | (M extends keyof ComputesResults ? ComputesResults[M] : never)
      | (M extends keyof ComposesResults ? ComposesResults[M] : never)
      | (M extends keyof CreatesResults ? CreatesResults[M] : never)
  : WireData

/** The name of an event any app sends (E3.2). */
export type EventName = (typeof COMPUTES_EVENTS)[number] | (typeof COMPOSES_EVENTS)[number] | (typeof CREATES_EVENTS)[number]

/** Every event name any app sends, for telling one that came off the wire. */
export const EVENT_NAMES: ReadonlySet<string> = new Set<EventName>([...COMPUTES_EVENTS, ...COMPOSES_EVENTS, ...CREATES_EVENTS])

/** Whether a name off the wire is an event a server sends. */
export function isEventName(name: unknown): name is EventName {
  return typeof name === 'string' && EVENT_NAMES.has(name)
}

/** What an event carries: the shape the server declares (D2161), or untyped where it declares none. */
export type EventData<E extends EventName> = E extends keyof DeclaredEventData ? DeclaredEventData[E] : WireData

/** An event as a listener gets it: its name, and what it carries, known by the name. */
export type EventArgs = { [E in EventName]: [name: E, data: EventData<E>] }[EventName]

export type EventHandler = (...event: EventArgs) => void
export type CloseHandler = (code: number, requested: boolean) => void

export interface LinkOptions {
  url: string
  user: string
  password: string
  create?: boolean
  /** Come in with the recovery key instead of the password: `password` is then the *new* one. */
  recoveryKey?: string
  /** Make the new document from this upload (`POST /api/uploads`, D440); with `create`. */
  upload?: string
  /** With `upload`: keep the file inside the document (the default) for an exact round trip (D439). */
  keepOriginal?: boolean
  /** With `upload`: what the document is about (Markdown) and its tags: kept plain in the file, so anybody who can list
   *  the server can read them. */
  description?: string
  tags?: string[]
  /** The client's own locale (E5.7, D31) — always a client setting, never stored on the server. Omitted, it is not
   *  sent and the server assumes 'en'. */
  locale?: string
  socket?: (url: string) => SocketLike
}

/** The things a session needs from a connection (a fake one stands in for it in tests). */
export interface LinkLike {
  connect(): Promise<Welcome>
  /** A request whose answer the server declares: typed by it. */
  request<M extends DeclaredMethod>(method: M, ...params: ParamsOf<M>): Promise<Result<M>>
  /** A request whose answer the server does not declare yet: typed by its caller. */
  request<T = WireData>(...call: UntypedCall): Promise<T>
  /** Any request, passed on as it came (its answer not known). */
  request(...call: Call): Promise<unknown>
  onEvent(handler: EventHandler): void
  onClose(handler: CloseHandler): void
  close(): void
}

export class Link implements LinkLike {
  private socket: SocketLike | null = null
  private nextId = 1
  private pending = new Map<number, { resolve: (value: WireData) => void; reject: (error: ProtocolError) => void }>()
  private eventHandlers: EventHandler[] = []
  private closeHandlers: CloseHandler[] = []
  private requestedClose = false
  private closed = false

  constructor(private options: LinkOptions) {}

  onEvent(handler: EventHandler) {
    this.eventHandlers.push(handler)
  }

  onClose(handler: CloseHandler) {
    this.closeHandlers.push(handler)
  }

  connect(): Promise<Welcome> {
    const { url, user, password, create = false, recoveryKey, locale, upload, keepOriginal, description, tags } = this.options
    const make = this.options.socket ?? ((u: string) => new WebSocket(u) as unknown as SocketLike)
    const socket = (this.socket = make(url))
    return new Promise<Welcome>((resolve, reject) => {
      socket.onopen = () => {
        const id = this.nextId++
        this.pending.set(id, { resolve, reject })
        const params: Record<string, unknown> =
          recoveryKey === undefined ? { user, password, create } : { user, password, recovery_key: recoveryKey }
        params.protocol = PROTOCOL // a server refuses a hello without it, or with another version, with 4426 (D2162)
        if (locale !== undefined) params.locale = locale
        if (upload !== undefined && create) {
          params.upload = upload
          params.keep_original = keepOriginal !== false
          if (description) params.description = description
          if (tags?.length) params.tags = tags
        }
        socket.send(JSON.stringify({ id, method: 'hello', params }))
      }
      socket.onmessage = (event) => this.receive(String(event.data))
      socket.onclose = (event) => {
        this.closed = true
        const error = new ProtocolError('closed', t('the connection closed ({code})', { code: event.code }))
        reject(error) // no effect once the welcome has come; before it, nobody is left waiting for ever
        for (const waiting of this.pending.values()) waiting.reject(error)
        this.pending.clear()
        for (const handler of this.closeHandlers) handler(event.code, this.requestedClose)
      }
    })
  }

  request<M extends DeclaredMethod>(method: M, ...params: ParamsOf<M>): Promise<Result<M>>
  request<T>(...call: UntypedCall): Promise<T>
  request(...call: Call): Promise<unknown>
  request(...[method, params = {}]: Call): Promise<unknown> {
    if (!this.socket || this.closed) return Promise.reject(new ProtocolError('closed', t('not connected')))
    const id = this.nextId++
    const sent = new Promise<WireData>((resolve, reject) => this.pending.set(id, { resolve, reject }))
    this.socket.send(JSON.stringify({ id, method, params }))
    return sent
  }

  close() {
    this.requestedClose = true
    this.socket?.close(1000)
  }

  private receive(text: string) {
    let frame: WireData
    try {
      frame = JSON.parse(text)
    } catch {
      return
    }
    if (typeof frame.event === 'string') {
      // (an event the description does not have, as a newer server may send, has nobody here who knows it)
      if (isEventName(frame.event)) for (const handler of this.eventHandlers) handler(frame.event, frame.data as never)
      return
    }
    const waiting = this.pending.get(frame.id)
    if (!waiting) return
    this.pending.delete(frame.id)
    if (frame.ok) waiting.resolve(frame.result)
    else waiting.reject(new ProtocolError(frame.error?.code ?? 'internal', frame.error?.message ?? t('request failed'), frame.error?.retry_after))
  }
}

/** `ws(s)://host/api/<app>/docs/<id>/ws` for the page's own server (or for the server named by `?server=` in dev).
 *  Without `app`, the address without one (D431): the server opens the first app that has the document. */
export function socketUrl(doc: string, page: { protocol: string; host: string }, app?: string): string {
  const scheme = page.protocol === 'https:' ? 'wss' : 'ws'
  const where = app ? `/api/${encodeURIComponent(app)}/docs/` : '/api/docs/'
  return `${scheme}://${page.host}${where}${encodeURIComponent(doc)}/ws`
}

/** The close code of a window whose document the server could not write to its disk (D2013): the last edit did not
 *  happen, and the window connects again (unlike 1013, which is final). */
export const NOT_SAVED_CLOSE = 4507

/** The close code of a window whose document's process on the server died (D1886): the document starts again from its
 *  journal, with everything that was saved, and the window connects again. */
export const RESTARTED_CLOSE = 4512

/** The close code of a document the server holds closed after its process died too often (D1886): final, until an
 *  administrator opens it again. */
export const HELD_CLOSE = 4513

/** What a close code of the handshake means for the person. */
export function closeMessage(code: number): string {
  switch (code) {
    case 4400:
      return t('The server did not understand the request.')
    case 4401:
      return t('The name or password is not right.')
    case 4403:
      return t('This page is not allowed to use that server.')
    case 4404:
      return t('There is no such document.')
    case 4408:
      return t('The server did not hear from the page in time.')
    case 4426:
      return t('This page is too old or too new for the server. Reload it.')
    case 4429:
      return t('Too many tries. Try again in a little while.')
    case 4423:
      return t('An editor or owner has to open this document first. This window will open it as soon as one has.')
    case 1013:
      return t('The document is full, or the connection was too slow.')
    case NOT_SAVED_CLOSE:
      return t('Your last edit was not saved: the server could not write it to its disk. This window connects again.')
    case RESTARTED_CLOSE:
      return t('The document was restarted on the server. Everything that was saved is there; your last change may not have been.')
    case HELD_CLOSE:
      return t('This document cannot be opened right now; the administrator has been told.')
    default:
      return t('The connection to the server was lost.')
  }
}
