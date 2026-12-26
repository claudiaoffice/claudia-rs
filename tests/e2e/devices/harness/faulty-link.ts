// A link between two devices that loses, holds back and reorders the peer protocol's messages (Taiga #1064): a relay on
// 127.0.0.1 that the dialling device dials instead of the other, and that reads the bytes it passes as the protocol's
// frames (D3160, D3165): the preamble, then each frame a `u32` length, big-endian, that counts the byte naming its
// kind and the message after it. It never reads a message itself, so it knows nothing of the protocol but its frames.
//
// Each way of the link has rules a test sets while the devices run: frames of a kind dropped, held back until the test
// lets them go while the others pass, or each delayed. Cut, the link is a pulled cable, as `network.ts` makes it: what
// was sent goes nowhere, a new dial is refused, and once it is back the connections that went quiet are closed, so that
// the devices dial again.
import { createConnection, createServer, type Server, type Socket } from 'node:net'
import { once } from 'node:events'

/** The bytes each end sends first (D3160, D3202): `claudia`, a zero byte, the major and the minor version, 32 random. */
const PREAMBLE_BYTES = 44
/** The bytes of a frame's length. */
const LENGTH_BYTES = 4

/** The kinds of the peer protocol's messages, by the byte that names each (D3165, D3202). */
export const Kind = {
  hello: 1,
  have: 2,
  steps: 3,
  locks: 4,
  caughtUp: 5,
  acknowledgement: 6,
  presence: 7,
  preview: 8,
  ping: 9,
  closing: 10,
  deviceHello: 11,
  tags: 12,
  offer: 13,
  offerAnswer: 14,
  offerWithdrawn: 15,
  offeredDocument: 16,
  peopleHave: 17,
  people: 18,
} as const
export type KindName = keyof typeof Kind

/** Reads the frames of one way of a connection from its bytes as they come: the preamble, then whole frames. */
class Frames {
  private buffered = Buffer.alloc(0)
  private preambleRead = false

  /** Every whole piece the bytes so far complete: the preamble first, then each frame with its length. */
  push(bytes: Buffer): Piece[] {
    this.buffered = Buffer.concat([this.buffered, bytes])
    const pieces: Piece[] = []
    for (;;) {
      const length = this.preambleRead ? frameLength(this.buffered) : PREAMBLE_BYTES
      if (length === null || this.buffered.length < length) return pieces
      const whole = this.buffered.subarray(0, length)
      pieces.push({ bytes: whole, kind: this.preambleRead ? (whole[LENGTH_BYTES] ?? null) : null })
      this.buffered = this.buffered.subarray(length)
      this.preambleRead = true
    }
  }
}

/** The whole length of the frame `bytes` begin with, its length's bytes included; `null` until they came. */
function frameLength(bytes: Buffer): number | null {
  return bytes.length < LENGTH_BYTES ? null : LENGTH_BYTES + bytes.readUInt32BE(0)
}

/** A whole piece of one way of a connection: the preamble, whose kind is `null`, or a frame with the byte of its kind. */
interface Piece {
  bytes: Buffer
  kind: number | null
}

/** One way of the link: what it does to the frames sent that way, on every connection it passes. */
export class Way {
  /** Frames dropped so far, by kind name, so that a test sees its rule took effect. */
  readonly dropped = new Map<KindName, number>()
  /** Whether a "caught up" was sent this way: whoever sent it sends every later step this way too (D3164). */
  sentCaughtUp = false
  private readonly dropping = new Map<number, number>()
  private readonly holding = new Set<number>()
  private delayMs = 0
  private readonly held: { send: (bytes: Buffer) => void; bytes: Buffer }[] = []

  /** Drops the next `count` frames of `kind` sent this way, on whichever connection. */
  drop(kind: KindName, count = 1): void {
    this.dropping.set(Kind[kind], (this.dropping.get(Kind[kind]) ?? 0) + count)
  }

  /** Holds back every frame of `kind` sent this way from now on, while the others pass, until `release`. */
  hold(kind: KindName): void {
    this.holding.add(Kind[kind])
  }

  /** How many frames are held back now. */
  get heldCount(): number {
    return this.held.length
  }

  /** Lets the frames held back go, in the order they came, and holds back no more. */
  release(): void {
    this.holding.clear()
    for (const { send, bytes } of this.held.splice(0)) send(bytes)
  }

  /** Delays every frame sent this way from now on by `ms`, each in its order: 0 passes them at once again. */
  delay(ms: number): void {
    this.delayMs = ms
  }

  /** What this way does to `piece`, whose bytes `send` passes on to the other end. */
  pass({ bytes, kind }: Piece, send: (bytes: Buffer) => void): void {
    if (kind === Kind.caughtUp) this.sentCaughtUp = true
    const dropping = kind === null ? 0 : (this.dropping.get(kind) ?? 0)
    if (kind !== null && dropping > 0) {
      this.dropping.set(kind, dropping - 1)
      const name = kindName(kind)
      this.dropped.set(name, (this.dropped.get(name) ?? 0) + 1)
    } else if (kind !== null && this.holding.has(kind)) {
      this.held.push({ send, bytes })
    } else if (this.delayMs > 0) {
      setTimeout(() => { send(bytes); }, this.delayMs)
    } else {
      send(bytes)
    }
  }
}

function kindName(kind: number): KindName {
  const name = (Object.keys(Kind) as KindName[]).find((each) => Kind[each] === kind)
  if (!name) throw new Error(`no kind ${String(kind)}`)
  return name
}

/** A connection the link passes on: the dialling device's end, and its own to the device dialled. */
interface Passed {
  from: Socket
  to: Socket
}

/** The link between a dialling device and the device it dials, which loses, holds back and reorders frames. */
export class FaultyLink {
  /** What the link does to the frames the dialling device sends. */
  readonly toDialled = new Way()
  /** What the link does to the frames the dialled device sends back. */
  readonly toDialling = new Way()
  private taken = 0
  private server: Server | null = null
  private port: number | null = null
  private readonly passing = new Set<Passed>()
  private readonly quiet = new Set<Passed>()

  /** A link to the device that listens at `target` (`127.0.0.1:<port>`), not yet listening itself. */
  constructor(private readonly target: string) {}

  /** The address the dialling device dials (`--device`), once the link listens. */
  get address(): string {
    if (this.port === null) throw new Error('the link was never brought up')
    return `127.0.0.1:${String(this.port)}`
  }

  /** How many connections the link passes now. */
  get connections(): number {
    return this.passing.size
  }

  /** How many connections the link took since it was brought up first, so that a test sees whether a device dialled again. */
  get connectionsTaken(): number {
    return this.taken
  }

  /** Listens, on any free port the first time and on the same port after a cut. */
  async up(): Promise<void> {
    if (this.server) throw new Error('the link is up already')
    const server = createServer((from) => {
      this.pass(from)
    })
    server.listen(this.port ?? 0, '127.0.0.1')
    await once(server, 'listening')
    const address = server.address()
    if (address === null || typeof address === 'string') throw new Error('the link listens on no port')
    this.port = address.port
    this.server = server
  }

  /** Cuts the link: new dials are refused, and the connections open now pass nothing more either way. */
  async cut(): Promise<void> {
    const server = this.server
    if (!server) throw new Error('the link is cut already')
    this.server = null
    for (const passed of this.passing) this.quiet.add(passed)
    this.passing.clear()
    const closed = once(server, 'close')
    server.close()
    await closed
  }

  /** Brings the link back on the same port, and ends the connections that went quiet. */
  async back(): Promise<void> {
    for (const passed of this.quiet) destroy(passed)
    this.quiet.clear()
    await this.up()
  }

  /** Stops the link and every connection it passes. */
  async down(): Promise<void> {
    const server = this.server
    this.server = null
    for (const passed of [...this.passing, ...this.quiet]) destroy(passed)
    this.passing.clear()
    this.quiet.clear()
    if (server) {
      const closed = once(server, 'close')
      server.close()
      await closed
    }
  }

  private pass(from: Socket): void {
    const [host, port] = this.target.split(':')
    const to = createConnection({ host, port: Number(port) })
    const passed = { from, to }
    this.taken += 1
    this.passing.add(passed)
    for (const [socket, other, way] of [
      [from, to, this.toDialled],
      [to, from, this.toDialling],
    ] as const) {
      socket.setNoDelay(true)
      const frames = new Frames()
      // A cut link passes nothing more on its quiet connections: what comes is lost, as on a pulled cable.
      const send = (bytes: Buffer) => {
        if (this.passing.has(passed)) other.write(bytes)
      }
      socket.on('data', (bytes: Buffer) => {
        if (!this.passing.has(passed)) return
        for (const piece of frames.push(bytes)) way.pass(piece, send)
      })
      // An end closed while the link is up closes the other, as TCP passes it on; while it is cut, nothing reaches the
      // other end, which stays open until the link is back.
      const end = () => {
        socket.destroy()
        if (this.passing.delete(passed)) other.destroy()
      }
      socket.on('error', end)
      socket.on('close', end)
    }
  }
}

function destroy({ from, to }: Passed): void {
  from.destroy()
  to.destroy()
}
