// The window's link to its own device, kept open (Taiga #1048, design skeleton §2.7): connecting, the welcome, and after
// a loss connecting again by itself until the device answers, or says no for good.
import { closeMessage, HELD_CLOSE, ProtocolError } from '../protocol'
import type { Welcome } from '../protocol-4.generated'
import { WindowClosed, type WindowSocket } from './window-socket'

export type WindowStatus = 'connecting' | 'open' | 'reconnecting' | 'closed'

/** The part of a window's state this module keeps: how its link stands, and why it ended, if it did. */
export interface WindowLinkState {
  status: WindowStatus
  error: string
}

/** The close codes that will not change by trying again: protocol 3's (D3005 keeps them), so a window ends on the same
 *  codes whichever protocol it speaks. Any other close, a device killed (1006), stopping (1001) or restarting a
 *  document (4512), is followed by connecting again. */
const FINAL_CLOSES = new Set([4400, 4401, 4403, 4404, 4408, 4426, 1013, HELD_CLOSE])

/** A refused hello that changes by itself: the window socket closed before the answer, or the document was being
 *  started again. Any other refusal is final. */
const STILL_COMING = new Set(['closed', 'restarted'])

/** The waits before each attempt to get back: a device that was killed starts again in about a second, and the owner's
 *  scenarios give 5 s (`two-devices.feature`); after the third, every second, for as long as the window is open, as a
 *  device dials a peer (D3164). */
const WAITS = [250, 500, 1000]

/** How long an attempt waits for the welcome: a device welcomes a window only after recovering its documents
 *  (skeleton §2.7), and a hello that hangs must not hold the next attempt up. */
const ATTEMPT_MS = 1000

export interface ReconnectingOptions {
  waits?: readonly number[]
  attemptMs?: number
  sleep?: (ms: number) => Promise<void>
}

/** Called with every welcome, the first and each after connecting again, before the window counts as open. */
export type Welcomed = (welcome: Welcome, socket: WindowSocket) => void | Promise<void>

export class Reconnecting {
  /** The socket the window is open on; `null` while connecting, reconnecting or closed. */
  socket: WindowSocket | null = null
  private closing = false
  private tasks = new Set<Promise<unknown>>()
  private waits: readonly number[]
  private attemptMs: number
  private sleep: (ms: number) => Promise<void>

  constructor(
    private state: WindowLinkState,
    private makeSocket: () => WindowSocket,
    private welcomed: Welcomed,
    options: ReconnectingOptions = {},
  ) {
    this.waits = options.waits ?? WAITS
    this.attemptMs = options.attemptMs ?? ATTEMPT_MS
    this.sleep = options.sleep ?? ((ms) => new Promise((resolve) => setTimeout(resolve, ms)))
  }

  /** Connect, or take `welcomed`, a socket the device has already welcomed (the opening's own, so that the device sees
   *  one window, not one that comes, goes and comes again). A refused hello is thrown. */
  async open(welcomed?: { socket: WindowSocket; welcome: Welcome }): Promise<void> {
    this.state.status = 'connecting'
    try {
      if (welcomed) await this.adopt(welcomed.socket, welcomed.welcome)
      else await this.attempt()
    } catch (error) {
      this.end(messageOf(error))
      throw error
    }
  }

  close(): void {
    this.closing = true
    const socket = this.socket
    this.socket = null
    socket?.close()
    this.state.status = 'closed'
  }

  /** Resolves when connecting again, if it was started, is over. */
  async settled(): Promise<void> {
    while (this.tasks.size > 0) await Promise.allSettled([...this.tasks])
  }

  private async attempt(): Promise<void> {
    const socket = this.makeSocket()
    let answered = false
    void this.sleep(this.attemptMs).then(() => {
      if (!answered) socket.close()
    })
    let welcome
    try {
      welcome = await socket.connect()
    } catch (error) {
      socket.close() // a hello refused by an answer leaves the socket open
      throw error
    } finally {
      answered = true
    }
    await this.adopt(socket, welcome)
  }

  private async adopt(socket: WindowSocket, welcome: Welcome) {
    if (this.closing) {
      socket.close()
      return
    }
    socket.onClose((code, requested) => this.lost(socket, code, requested))
    this.socket = socket
    await this.welcomed(welcome, socket)
    this.state.status = 'open'
    this.state.error = ''
  }

  private lost(socket: WindowSocket, code: number, requested: boolean) {
    if (socket !== this.socket) return
    this.socket = null
    if (requested || this.closing) {
      this.state.status = 'closed'
      return
    }
    if (FINAL_CLOSES.has(code)) {
      this.end(closeMessage(code))
      return
    }
    this.state.status = 'reconnecting'
    this.track(this.reconnect())
  }

  private async reconnect() {
    for (let attempt = 0; this.state.status === 'reconnecting'; attempt++) {
      await this.sleep(this.waits[Math.min(attempt, this.waits.length - 1)] ?? ATTEMPT_MS)
      if (this.closing || this.state.status !== 'reconnecting') return
      try {
        await this.attempt()
        return
      } catch (error) {
        if (isFinal(error)) {
          this.end(messageOf(error))
          return
        }
      }
    }
  }

  private end(error: string) {
    this.state.status = 'closed'
    this.state.error = error
  }

  private track(task: Promise<unknown>) {
    this.tasks.add(task)
    const done = () => this.tasks.delete(task)
    task.then(done, done)
  }
}

function isFinal(error: unknown): boolean {
  if (error instanceof WindowClosed) return error.closeCode !== null && FINAL_CLOSES.has(error.closeCode)
  return !(error instanceof ProtocolError) || !STILL_COMING.has(error.code)
}

/** A refusal in words for the person: a closed socket by its close code, a protocol 3 server by its version's. */
function messageOf(error: unknown): string {
  if (error instanceof WindowClosed) return closeMessage(error.closeCode ?? 0)
  if (error instanceof ProtocolError) return error.code === 'unsupported_protocol' ? closeMessage(4426) : error.message
  return closeMessage(0)
}
