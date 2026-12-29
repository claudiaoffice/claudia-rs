// Real `claudia` devices for the end-to-end tests (D3019): each a program of its own, with its data folder, the ports
// it says in its log, stopped by closing its standard input (`--until-input-closes`, on every system), killed, started
// again on the same ports, and read over the debug route for its fingerprint (D3100, D3101).
import { spawn, type ChildProcess } from 'node:child_process'
import { copyFileSync, createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { once } from 'node:events'
import { sendAndAccept } from './sending.js'

/** The top of the repository. */
export const ROOT = resolve(import.meta.dirname, '..', '..', '..', '..')
/** How long a program may take to say where it listens, and to end once stopped. */
const START_MS = 30_000
const STOP_MS = 30_000
/** The lines the program logs once it serves: where its windows are served, then where other devices connect. */
const LISTENING = /\blistening address=127\.0\.0\.1:(\d+)/
const LISTENING_FOR_DEVICES = /\blistening for devices address=127\.0\.0\.1:(\d+)/
/** The colours a log may carry, taken out before a line is read. */
// eslint-disable-next-line no-control-regex -- the escape character is what a colour starts with
const COLOURS = /\x1b\[[0-9;]*m/g
/** Whose devices they are, in the order they are made: a name for the test only, as who signs in is said in the window. */
const AUTHORS = ['Ana', 'Ben', 'Cleo']

/** The `claudia` program: `$CLAUDIA_BINARY`, else the workspace's debug build. */
export function claudiaBinary(): string {
  const binary = process.env.CLAUDIA_BINARY ?? join(ROOT, 'target', 'debug', process.platform === 'win32' ? 'claudia.exe' : 'claudia')
  if (!existsSync(binary)) throw new Error(`no claudia program at ${binary}: run \`cargo build --bin claudia\`, or set $CLAUDIA_BINARY`)
  return binary
}

/** The web build the devices serve: `$CLAUDIA_WEB`, else `web/.output/public`. */
export function webBuild(): string {
  const built = process.env.CLAUDIA_WEB ?? join(ROOT, 'web', '.output', 'public')
  if (!existsSync(join(built, 'index.html'))) throw new Error(`no web build at ${built}: run \`npm ci && npm run build\` in web/`)
  return built
}

/** What a device shows of a document, from the debug route. */
export interface Fingerprint {
  document: string
  main: { texts: { text: string }[]; pending: unknown[] } & Record<string, unknown>
  author_place: unknown
}

/** One `claudia` program, with a data folder of its own. */
export class HarnessDevice {
  /** Where it serves the web build, its windows and the debug route; set by its first start. */
  port: number | null = null
  /** Where other devices connect to it; set by its first start. */
  peerAddress: string | null = null
  /** The web build it serves, at every start. */
  web: string | null = null
  /** How many seconds its wall clock is set ahead of the system's, or behind for a negative number (D3185). */
  clockOffset = 0
  /** Whether a test stopped or killed it: its pages then dial it in vain until it is back. */
  wasStopped = false
  /** Whether other devices can reach it. */
  private isReached = true
  private process: ChildProcess | null = null
  private starts = 0
  /** What its program has said in this start so far, without colours. */
  private said = ''

  constructor(
    readonly name: string,
    readonly author: string,
    readonly data: string,
    private readonly logs: string,
  ) {}

  /** The address of its web build, once started. */
  get url(): string {
    if (this.port === null) throw new Error(`${this.name} was never started`)
    return `http://127.0.0.1:${String(this.port)}`
  }

  /** Writes its settings file before it starts. */
  writeSettings(settings: string): void {
    mkdirSync(this.data, { recursive: true })
    writeFileSync(join(this.data, 'settings.toml'), settings)
  }

  /** Its settings turn off being reached by other devices (D3212), so that none dials it: said before it starts, after its settings
   *  were written. */
  isNotReached(): void {
    this.isReached = false
    const file = join(this.data, 'settings.toml')
    writeFileSync(file, readFileSync(file, 'utf8').replace('format = 1\n', 'format = 1\nlisten = false\n'))
  }

  /** Its computer is called `name`, instead of as this one is: said before a test starts it. */
  async isCalled(name: string): Promise<void> {
    await this.start()
    await this.stop()
    // The next device made may be given the ports this one had, so they are not asked for again: nobody knows them yet.
    this.port = null
    this.peerAddress = null
    const file = join(this.data, 'device.toml')
    writeFileSync(file, readFileSync(file, 'utf8').replace(/^name = .*$/m, `name = ${JSON.stringify(name)}`))
  }

  /** Where the program keeps its documents: in the data folder, as one is named with `--data` (D3222). */
  get workingFolder(): string {
    return join(this.data, 'Claudia')
  }

  /** The names a person sees in the working folder, in order: no hidden files. */
  filesSeen(): string[] {
    return readdirSync(this.workingFolder).filter((name) => !name.startsWith('.')).sort()
  }

  /** Copies the file of the document `doc` from `other`'s working folder into its own, as a person copies a claudia file,
   *  before it starts or while it runs: the program makes the rest (D3074, D3220, D3225). */
  copyDocumentFrom(other: HarnessDevice, doc: string): void {
    // A document's id is its first step's: the opening's 16 hex digits and the counter: the first of the file's lines that is a step (D3110).
    const [opening = '', counter = ''] = doc.split('-')
    const first = `"id":{"o":"${opening}","n":${counter}}`
    const file = other.filesSeen().find((name) => readFileSync(join(other.workingFolder, name), 'utf8').split('\n').find((line) => line.startsWith('{"t":"step"'))?.includes(first))
    if (!file) throw new Error(`${other.name} has no file of the document ${doc}`)
    mkdirSync(this.workingFolder, { recursive: true })
    copyFileSync(join(other.workingFolder, file), join(this.workingFolder, file))
  }

  /** Connects it to `other`, both running, as two people do it: this one sends the document `doc`, which it has, to `other`
   *  at `address`, its own or that of a relay before it, and `other`'s person accepts. They stay places of each other also
   *  after a restart. The one way tests connect two devices (E18.14). */
  async connectTo(other: HarnessDevice, doc: string, address = other.peerAddress): Promise<void> {
    if (!address) throw new Error(`${this.name} cannot reach a device that was never started`)
    await sendAndAccept(this, other, address, doc)
  }

  /** Starts its program and returns once it says where it listens: on any free ports the first time, the same after. */
  async start(): Promise<void> {
    if (this.process) throw new Error(`${this.name} runs already`)
    const line = ['--data', this.data, '--port', String(this.port ?? 0), '--debug', '--until-input-closes']
    if (this.isReached) line.push('--listen', this.peerAddress ?? '127.0.0.1:0')
    if (this.clockOffset !== 0) line.push('--debug-clock-offset', String(this.clockOffset))
    if (this.web !== null) line.push('--web', this.web)
    this.starts += 1
    const log = createWriteStream(join(this.logs, `${this.name}-${String(this.starts)}.log`))
    const child = spawn(claudiaBinary(), line, { stdio: ['pipe', 'ignore', 'pipe'] })
    this.process = child
    this.said = ''
    child.stderr.setEncoding('utf8')
    child.stderr.on('data', (chunk: string) => {
      this.said += chunk.replace(COLOURS, '')
    })
    child.once('exit', () => {
      if (this.process === child) this.process = null
    })
    const [port, peerPort] = await listeningPorts(child, log, this.isReached)
    if (this.port !== null && this.port !== port) throw new Error(`${this.name} came back on port ${String(port)}`)
    this.port = port
    this.peerAddress = peerPort === null ? null : `127.0.0.1:${String(peerPort)}`
  }

  /** Stops its program as Ctrl-C does, so that every document closes cleanly: its exit code. */
  async stop(): Promise<number | null> {
    this.wasStopped = true
    const child = this.running()
    const ended = once(child, 'exit')
    child.stdin?.end()
    const [code] = (await withTimeout(ended, STOP_MS, `${this.name} did not stop`)) as [number | null]
    return code
  }

  /** Kills its program at once, as a crash does: nothing is closed cleanly. */
  async kill(): Promise<void> {
    this.wasStopped = true
    const child = this.running()
    const ended = once(child, 'exit')
    child.kill('SIGKILL')
    await withTimeout(ended, STOP_MS, `${this.name} did not end when killed`)
  }

  /** Waits until its program has said a line that `pattern` matches in this start, as the log comes. */
  async says(pattern: RegExp, ms = START_MS): Promise<void> {
    const started = Date.now()
    while (!this.said.split('\n').some((line) => pattern.test(line))) {
      if (Date.now() - started > ms) throw new Error(`${this.name} did not say ${String(pattern)} within ${String(ms)} ms`)
      await new Promise((later) => setTimeout(later, 25))
    }
  }

  /** Whether its program runs. */
  get isRunning(): boolean {
    return this.process !== null
  }

  /** What it shows of `document` now, over its debug route. */
  async fingerprint(document: string): Promise<Fingerprint> {
    const answer = await fetch(`${this.url}/debug/documents/${encodeURIComponent(document)}/fingerprint`)
    if (answer.status !== 200) throw new Error(`${this.name} gave no fingerprint of ${document}: ${String(answer.status)}`)
    return (await answer.json()) as Fingerprint
  }

  /** Everything its program said, every start of it, in order. */
  logText(): string {
    const said: string[] = []
    for (let start = 1; start <= this.starts; start++) {
      const log = join(this.logs, `${this.name}-${String(start)}.log`)
      said.push(`--- ${this.name}-${String(start)}.log`, existsSync(log) ? readFileSync(log, 'utf8') : '')
    }
    return said.join('\n')
  }

  private running(): ChildProcess {
    if (!this.process) throw new Error(`${this.name} does not run`)
    return this.process
  }
}

/** The devices of one test, all stopped when it ends. */
export class HarnessDevices {
  readonly all: HarnessDevice[] = []
  private readonly logs: string

  constructor(private readonly root: string) {
    this.logs = join(root, 'logs')
    mkdirSync(this.logs, { recursive: true })
  }

  /** One more device, not started. */
  make(): HarnessDevice {
    const author = AUTHORS[this.all.length] ?? `device-${String(this.all.length)}`
    const device = new HarnessDevice(author.toLowerCase(), author, join(this.root, author.toLowerCase()), this.logs)
    this.all.push(device)
    return device
  }

  /** Stops every device still running; one that does not stop in time is killed. */
  async stopAll(): Promise<void> {
    for (const device of this.all.filter((each) => each.isRunning)) {
      try {
        await device.stop()
      } catch {
        await device.kill()
      }
    }
  }

  /** What every device said, for a test that failed. */
  logsOfAll(): string {
    return this.all.map((device) => `=== ${device.name}\n${device.logText()}`).join('\n')
  }
}

/** The two ports the program says, read from its log as it comes, which is copied to `log`; no second one, unless it `isReached`
 *  by other devices. */
async function listeningPorts(child: ChildProcess, log: NodeJS.WritableStream, isReached: boolean): Promise<[number, number | null]> {
  const stderr = child.stderr
  if (!stderr) throw new Error('no standard error to read')
  return withTimeout(
    new Promise<[number, number | null]>((found, failed) => {
      let port: number | null = null
      let rest = ''
      stderr.setEncoding('utf8')
      stderr.on('data', (chunk: string) => {
        log.write(chunk)
        rest += chunk
        const lines = rest.split('\n')
        rest = lines.pop() ?? ''
        for (const line of lines.map((each) => each.replace(COLOURS, ''))) {
          const forDevices = LISTENING_FOR_DEVICES.exec(line)
          const forWindows = LISTENING.exec(line)
          if (forDevices && port !== null) found([port, Number(forDevices[1])])
          else if (forWindows) port = Number(forWindows[1])
          if (port !== null && !isReached) found([port, null])
        }
      })
      child.once('exit', (code) => {
        failed(new Error(`claudia ended with ${String(code)} before it said where it listens`))
      })
    }),
    START_MS,
    'claudia did not say where it listens',
  )
}

/** `promise`, or an error saying `what` after `ms`. */
async function withTimeout<T>(promise: Promise<T>, ms: number, what: string): Promise<T> {
  let timer: NodeJS.Timeout | undefined
  const late = new Promise<never>((_, failed) => {
    timer = setTimeout(() => {
      failed(new Error(`${what} within ${String(ms)} ms`))
    }, ms)
  })
  try {
    return await Promise.race([promise, late])
  } finally {
    clearTimeout(timer)
  }
}
