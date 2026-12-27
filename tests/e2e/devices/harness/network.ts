// The network between two devices, which a test breaks and brings back (two-devices.feature, Taiga #1065): a relay on
// 127.0.0.1 that the dialling device dials instead of the other, and that passes the bytes on both ways.
//
// Broken, it is as a cable pulled out: what was sent on a connection goes nowhere and nothing says so, so each device
// learns of it only by hearing nothing (the link's quiet time); and a new dial is refused, as by a host that cannot be
// reached. Back, it listens again on the same port, and the connections that went quiet are closed, as their devices
// count them ended already: each device dials again as it would on a real network.
import { createConnection, createServer, type Server, type Socket } from 'node:net'
import { once } from 'node:events'
import { Transform } from 'node:stream'
import { behindARouter, Frames } from './frames.js'

/** A connection the relay passes on: the dialling device's end, and its own to the device dialled. */
interface Passed {
  from: Socket
  to: Socket
  /** What the dialling device sends, on its way: its port hidden, so that the other never dials it past the relay. */
  hidden: Transform
}

/** Passes on what a dialling device sends, its port hidden (`behindARouter`). */
function hidingThePort(): Transform {
  const frames = new Frames()
  return new Transform({
    transform(bytes: Buffer, _encoding, passOn) {
      passOn(null, Buffer.concat(frames.push(bytes).map((piece) => behindARouter(piece).bytes)))
    },
  })
}

/** The relay between a dialling device and the device it dials. */
export class Network {
  private server: Server | null = null
  private port: number | null = null
  private readonly passing = new Set<Passed>()
  private readonly quiet = new Set<Passed>()

  /** A relay to the device that listens at `target` (`127.0.0.1:<port>`), not yet listening itself. */
  constructor(private readonly target: string) {}

  /** The address the dialling device sends to, once the relay listens. */
  get address(): string {
    if (this.port === null) throw new Error('the network was never brought up')
    return `127.0.0.1:${String(this.port)}`
  }

  /** Whether the network is broken now. */
  get isBroken(): boolean {
    return this.server === null
  }

  /** Listens, on any free port the first time and on the same port after a break. */
  async up(): Promise<void> {
    if (this.server) throw new Error('the network is up already')
    const server = createServer((from) => {
      this.pass(from)
    })
    server.listen(this.port ?? 0, '127.0.0.1')
    await once(server, 'listening')
    const address = server.address()
    if (address === null || typeof address === 'string') throw new Error('the relay listens on no port')
    this.port = address.port
    this.server = server
  }

  /** Breaks the network: new dials are refused, and the connections open now pass nothing more either way. */
  async break(): Promise<void> {
    const server = this.server
    if (!server) throw new Error('the network is broken already')
    this.server = null
    for (const passed of this.passing) {
      passed.from.unpipe(passed.hidden)
      passed.hidden.unpipe(passed.to)
      passed.to.unpipe(passed.from)
      // What comes now is lost, as on a pulled cable.
      passed.from.on('data', () => undefined)
      passed.to.on('data', () => undefined)
      // Unpiped, a socket stays paused: it would never see its device close it, and the server never closes.
      passed.from.resume()
      passed.to.resume()
      this.quiet.add(passed)
    }
    this.passing.clear()
    const closed = once(server, 'close')
    server.close()
    await closed
  }

  /** Brings the network back on the same port, and ends the connections that went quiet. */
  async back(): Promise<void> {
    for (const passed of this.quiet) {
      passed.from.destroy()
      passed.to.destroy()
    }
    this.quiet.clear()
    await this.up()
  }

  /** Stops the relay and every connection it passes. */
  async down(): Promise<void> {
    const server = this.server
    this.server = null
    for (const passed of [...this.passing, ...this.quiet]) {
      passed.from.destroy()
      passed.to.destroy()
    }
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
    const passed = { from, to, hidden: hidingThePort() }
    this.passing.add(passed)
    from.setNoDelay(true)
    to.setNoDelay(true)
    from.pipe(passed.hidden).pipe(to)
    to.pipe(from)
    // An end closed while the network is up closes the other, as TCP passes it on; while it is broken, nothing
    // reaches the other end, which stays open until the network is back.
    for (const [socket, other] of [[from, to], [to, from]] as const) {
      const end = () => {
        socket.destroy()
        if (this.passing.delete(passed)) other.destroy()
      }
      socket.on('error', end)
      socket.on('close', end)
    }
  }
}
