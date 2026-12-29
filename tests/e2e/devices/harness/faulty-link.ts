// A link between two devices that loses, holds back and reorders the peer protocol's messages (Taiga #1064): a relay on
// 127.0.0.1 that the dialling device dials instead of the other, and that reads the bytes it passes as the protocol's
// frames (`frames.ts`). The devices speak TLS (Taiga #1229), so the program `readable_link` stands on both sides of it: it has
// the keys of both, and hands the link the frames in the clear. The link reads no message itself but the dialling device's
// hello, whose port it hides, so that all the two say goes over the link.
//
// Each way of the link has rules a test sets while the devices run: frames of a kind dropped, held back until the test
// lets them go while the others pass, or each delayed. Cut, the link is a pulled cable, as `network.ts` makes it: what
// was sent goes nowhere, a new dial is refused, and once it is back the connections that went quiet are closed, so that
// the devices dial again.
import { createConnection, createServer, type Server, type Socket } from 'node:net'
import { spawn, type ChildProcess } from 'node:child_process'
import { once } from 'node:events'
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import { ROOT } from './devices.js'
import { behindARouter, Frames, type Piece } from './frames.js'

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

/** A device at an end of a link: its data folder has its key. */
export interface LinkedDevice {
  readonly name: string
  readonly data: string
  readonly peerAddress: string | null
}

/** The program that takes TLS off for a link: `$CLAUDIA_READABLE_LINK`, else the workspace's debug build. */
function readableLink(): string {
  const program = process.platform === 'win32' ? 'readable_link.exe' : 'readable_link'
  const binary = process.env.CLAUDIA_READABLE_LINK ?? join(ROOT, 'target', 'debug', 'examples', program)
  if (!existsSync(binary)) {
    throw new Error(`no program at ${binary}: run \`cargo build --example readable_link\`, or set $CLAUDIA_READABLE_LINK`)
  }
  return binary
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
  private secure: { program: ChildProcess; dialled: string; passesOnTo: string } | null = null

  /** A link from the device `dialling` to `dialled`, which listens already; not yet listening itself. */
  constructor(
    private readonly dialling: LinkedDevice,
    private readonly dialled: LinkedDevice,
  ) {}

  /** The address the dialling device sends to, once the link listens. */
  get address(): string {
    if (!this.secure) throw new Error('the link was never brought up')
    return this.secure.dialled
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
    this.secure ??= await this.takeTlsOff(`127.0.0.1:${String(address.port)}`)
  }

  /** Starts the program that has both devices' keys, and hands their frames to the link at `link`. */
  private async takeTlsOff(link: string): Promise<NonNullable<FaultyLink['secure']>> {
    if (!this.dialled.peerAddress) throw new Error(`${this.dialled.name} was never started`)
    const ends = [this.dialling.data, this.dialled.data, this.dialled.peerAddress, link]
    const program = spawn(readableLink(), ends, { stdio: ['pipe', 'pipe', 'inherit'] })
    const [line] = (await Promise.race([
      once(createInterface(program.stdout), 'line'),
      once(program, 'exit').then(() => { throw new Error('readable_link ended before it said where it listens') }),
    ])) as [string]
    const [dialled = '', passesOnTo = ''] = line.split(' ')
    return { program, dialled, passesOnTo }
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
    this.secure?.program.stdin?.end()
    this.secure = null
    if (server) {
      const closed = once(server, 'close')
      server.close()
      await closed
    }
  }

  private pass(from: Socket): void {
    const [host, port] = (this.secure?.passesOnTo ?? '').split(':')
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
        for (const piece of frames.push(bytes)) way.pass(socket === from ? behindARouter(piece) : piece, send)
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
