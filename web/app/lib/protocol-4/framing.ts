// Protocol 4's framing (D3005): JSON text frames over one WebSocket, requests numbered from 1, one answer to each
// request by its id, events pushed by name. This module knows frames, not methods or events: the window socket types
// those. Its refusals carry protocol 4's error, as the generated types describe it (D3128).
import type { ErrorCode, ProtocolError, User } from '../protocol-4.generated'
import { translate as t } from '../i18n'

/** The parts of the browser's WebSocket a window socket uses; the tests' scripted device stands in for it. */
export interface SocketLike {
  send(data: string): void
  close(code?: number): void
  onopen: (() => void) | null
  onmessage: ((event: { data: unknown }) => void) | null
  onclose: ((event: { code: number }) => void) | null
}

/** A request the device refused, with protocol 4's error code and words; `closed` when the window socket closed or
 *  was given up before the answer came (`WindowClosed`). */
export class Refused extends Error {
  readonly heldBy: User | null
  /** With `locked`: held in another window of this device, by its author (D3177). */
  readonly ownWindow: boolean
  readonly retryAfter: number | null
  /** With `signed_in_as_another`: who has opened the document on this device. */
  readonly signedIn: User | null

  constructor(
    readonly code: ErrorCode | 'closed',
    message: string,
    error: Pick<ProtocolError, 'held_by' | 'own_window' | 'retry_after' | 'signed_in'> = {},
  ) {
    super(message)
    this.heldBy = error.held_by ?? null
    this.ownWindow = error.own_window ?? false
    this.retryAfter = error.retry_after ?? null
    this.signedIn = error.signed_in ?? null
  }
}

/** A frame as it came off the wire, before anything knows its event or its method. */
export interface Frame {
  id?: unknown
  ok?: unknown
  result?: unknown
  error?: Partial<ProtocolError>
  event?: unknown
  data?: unknown
}

interface Waiting {
  resolve: (value: unknown) => void
  reject: (error: Refused) => void
}

/** Requests out and frames in on one socket: who holds the socket decides when to write, which events it knows, and
 *  when to give up on what still waits. A frame that is not a JSON object, or an answer nobody waits for, is dropped. */
export class Framing {
  private nextId = 1
  private waiting = new Map<number, Waiting>()

  constructor(
    private write: (text: string) => void,
    private event: (name: string, frame: Frame) => void,
  ) {}

  /** Send a request; resolves with its answer, rejects with its refusal or with what `failAll` is given. */
  request(method: string, params: unknown): Promise<unknown> {
    const id = this.nextId++
    const answered = new Promise<unknown>((resolve, reject) => this.waiting.set(id, { resolve, reject }))
    this.write(JSON.stringify({ id, method, params }))
    return answered
  }

  receive(text: string): void {
    const frame = parsed(text)
    if (!frame) return
    if (typeof frame.event === 'string') {
      this.event(frame.event, frame)
      return
    }
    const id = typeof frame.id === 'number' ? frame.id : null
    const waiting = id === null ? undefined : this.waiting.get(id)
    if (id === null || !waiting) return
    this.waiting.delete(id)
    if (frame.ok === true) waiting.resolve(frame.result)
    else waiting.reject(new Refused(frame.error?.code ?? 'internal', frame.error?.message ?? t('request failed'), frame.error))
  }

  /** Reject every request still waiting, as when the socket closed. */
  failAll(error: Refused): void {
    for (const waiting of this.waiting.values()) waiting.reject(error)
    this.waiting.clear()
  }
}

function parsed(text: string): Frame | null {
  try {
    const frame: unknown = JSON.parse(text)
    return typeof frame === 'object' && frame !== null ? frame : null
  } catch {
    return null
  }
}
