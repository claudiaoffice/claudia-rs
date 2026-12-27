// The window's link to its own device, kept open (Taiga #1048, design skeleton §2.7): connecting, the welcome, and after
// a loss connecting again by itself until the device answers, or says no for good.
import { translate as t } from '../i18n'
import { Refused } from './framing'
import type { FileLost } from '../lost-file'
import type { Welcome } from '../protocol-4.generated'
import { WindowClosed, type WindowSocket } from './window-socket'

/** How the window stands with its device: connecting the first time, open, connecting again after a loss, or ended. */
export type WindowStatus = 'connecting' | 'open' | 'reconnecting' | 'closed'

/** The part of a window's state this module keeps: how its link stands, and why it ended, if it did. */
export interface DeviceLinkState {
  status: WindowStatus
  error: string
  /** What became of the document's file, when that ended an open window (D3230). */
  fileLost: FileLost | null
}

/** The close codes of a window whose document's file was deleted, and replaced by another (D3230). */
const FILE_LOST: ReadonlyMap<number, FileLost> = new Map([
  [4404, 'gone'],
  [4514, 'replaced'],
])

/** The close codes that will not change by trying again (D3116; protocol 3's, which D3005 keeps). Any other close, a
 *  device killed (1006), stopping (1001), a window that fell behind (1011) or a document host started again (4512), is
 *  followed by connecting again. */
export const FINAL_CLOSES: ReadonlySet<number> = new Set([4400, 4401, 4403, 4404, 4408, 4426, 1013, 4513, 4514])

/** What a close code means for the person, in the window's words. */
export function closeWords(code: number): string {
  switch (code) {
    case 4400:
      return t('Your device did not understand this window. Reload the page.')
    case 4401:
      return t('Your device did not let this window in.')
    case 4403:
      return t('This page is not allowed to use that device.')
    case 4404:
      return t('There is no such document on your device.')
    case 4408:
      return t('Your device did not hear from this window in time.')
    case 4426:
      return t('This page is too old or too new for your device. Reload it.')
    case 1013:
      return t('Your device closed this window, as it fell too far behind.')
    case 4513:
      return t('This document cannot be opened until your device is started again.')
    case 4514:
      return t('The file of this document was replaced.')
    default:
      return t('The connection to your device was lost.')
  }
}

/** A refused hello that changes by itself: the window socket closed before the answer, or the document was being
 *  started again. Any other refusal is final. */
const STILL_COMING = new Set(['closed', 'restarted'])

/** The waits before each attempt to get back: a device that was killed starts again in about a second, and the owner's
 *  scenarios give 5 s (`two-devices.feature`); after the third, every second, for as long as the window is open. A
 *  window costs only its own device one hello a second while that device is down (D3116). */
const LAST_WAIT = 1000
const WAITS = [250, 500, LAST_WAIT]

/** How long an attempt waits for its socket to open at all: long, as a background tab under load opens slowly, but not
 *  for ever, as a device that took the connection and hangs before its upgrade would hold the next attempt up. */
const OPEN_MS = 5000

/** How long an attempt waits for the welcome once its hello went out: a device just started takes about half a second to
 *  check a password, more on a slow computer (D3192), and then recovers what a crash left; and a hello that hangs must not
 *  hold the next attempt up for ever. The time starts when the
 *  socket opens, not when it is made: a device that is down fails the socket by itself, and in a background tab under
 *  load a socket may take longer than this to open (seen in the check against a device, 2026-12-19). */
const ATTEMPT_MS = 5000

/** For tests: other waits, other times for an attempt, and time moved by hand. */
export interface DeviceLinkOptions {
  waits?: readonly number[]
  attemptMs?: number
  openMs?: number
  sleep?: (ms: number) => Promise<void>
}

/** Called with every welcome, the first and each after connecting again, before the window counts as open. */
export type Welcomed = (welcome: Welcome, socket: WindowSocket) => void | Promise<void>

/** The window's link to its own device (D3116): the first connect, or a socket already welcomed, and after a loss
 *  connecting again by itself, until the device welcomes the window or refuses for good. It keeps the window's status
 *  and why it ended, and hands every welcome on. */
export class DeviceLink {
  /** The socket the window is open on; `null` while connecting, reconnecting or closed. */
  socket: WindowSocket | null = null
  private closing = false
  private tasks = new Set<Promise<unknown>>()
  private waits: readonly number[]
  private attemptMs: number
  private openMs: number
  private sleep: (ms: number) => Promise<void>

  constructor(
    private state: DeviceLinkState,
    private makeSocket: () => WindowSocket,
    private welcomed: Welcomed,
    options: DeviceLinkOptions = {},
  ) {
    this.waits = options.waits ?? WAITS
    this.attemptMs = options.attemptMs ?? ATTEMPT_MS
    this.openMs = options.openMs ?? OPEN_MS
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

  /** Connects again after the document's file was replaced: the person asked for the new one. False when it was not. */
  openNewFile(): boolean {
    if (this.state.fileLost !== 'replaced') return false
    this.state.fileLost = null
    this.state.error = ''
    this.connectAgain()
    return true
  }

  /** Resolves when connecting again, if it was started, is over. */
  async settled(): Promise<void> {
    while (this.tasks.size > 0) await Promise.allSettled([...this.tasks])
  }

  private async attempt(): Promise<void> {
    const socket = this.makeSocket()
    let answered = false
    let opened = false
    void socket.sentHello.then(() => (opened = true))
    void this.sleep(this.openMs).then(() => {
      if (!opened && !answered) socket.abandon()
    })
    void socket.sentHello
      .then(() => this.sleep(this.attemptMs))
      .then(() => {
        if (!answered) socket.abandon() // refuses the hello at once, whether the device ever closes or not
      })
    let welcome
    try {
      welcome = await socket.connect()
    } catch (error) {
      socket.abandon() // a hello refused by an answer leaves the socket open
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
      this.end(closeWords(code), FILE_LOST.get(code))
      return
    }
    this.connectAgain()
  }

  private connectAgain() {
    this.state.status = 'reconnecting'
    this.track(this.reconnect())
  }

  private async reconnect() {
    for (let attempt = 0; this.state.status === 'reconnecting'; attempt++) {
      await this.sleep(this.waits[Math.min(attempt, this.waits.length - 1)] ?? LAST_WAIT)
      if (this.closing || this.state.status !== 'reconnecting') return
      try {
        await this.attempt()
        return
      } catch (error) {
        if (isFinal(error)) {
          this.end(messageOf(error), fileLostBy(error))
          return
        }
      }
    }
  }

  private end(error: string, fileLost: FileLost | null = null) {
    this.state.status = 'closed'
    this.state.error = error
    this.state.fileLost = fileLost
  }

  private track(task: Promise<unknown>) {
    this.tasks.add(task)
    const done = () => this.tasks.delete(task)
    task.then(done, done)
  }
}

function isFinal(error: unknown): boolean {
  if (error instanceof WindowClosed) return error.closeCode !== null && FINAL_CLOSES.has(error.closeCode)
  return !(error instanceof Refused) || !STILL_COMING.has(error.code)
}

/** What became of the file of a document that was open before, by why the window cannot come back. */
function fileLostBy(error: unknown): FileLost | null {
  if (error instanceof WindowClosed) return FILE_LOST.get(error.closeCode ?? 0) ?? null
  return error instanceof Refused && error.code === 'not_found' ? 'gone' : null
}

/** A refusal in words for the person: a closed socket by its close code, any other in the device's words. */
function messageOf(error: unknown): string {
  if (error instanceof WindowClosed) return closeWords(error.closeCode ?? 0)
  if (error instanceof Refused) return error.message
  return closeWords(0)
}
