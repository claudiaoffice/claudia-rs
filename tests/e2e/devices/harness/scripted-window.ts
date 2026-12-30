// A window on a device scripted over protocol 4 (doc/protocol/protocol-4.md), with no browser (Taiga #1064): its
// WebSocket, a hello, and `replace_text` one character at a time as a person types, each sent once the one before it is
// answered, as the web client sends them (D3120). It keeps its caret from the answers and from `named`, which says
// what the provisional ids of its lock session became, and keeps every event it was sent for a test to read.
import { helloOf } from './signing-in.js'

/** A character's id: its id series and its counter (D3013). */
export type CharId = [series: string, counter: number]

/** The character that begins a paragraph (D3111). */
const PARAGRAPH_BREAK = '\u2029'
/** How long a window waits for an answer before the test fails. */
const ANSWER_MS = 15_000
/** The same for a hello: a password is slow to check on purpose, a one-time code twice as slow (D3192), about a second on an idle
 *  computer and up to 20 s on one that builds beside the tests. */
const HELLO_MS = 60_000

/** A text chunk of protocol 4's `paragraphs` (3e). */
interface TextChunk {
  series: string
  start: number
  text: string
}
/** A paragraph of protocol 4's `paragraphs` (3e): its id is its paragraph break's. */
interface TextParagraph {
  id: CharId
  chunks: TextChunk[]
}
/** An event of protocol 4, by name, with its data. */
export interface WindowEvent {
  event: string
  data: unknown
}
/** An answer of protocol 4 (D3005). */
interface AnswerFrame {
  id: number
  ok: boolean
  result?: unknown
  error?: { code: string; message: string }
}
/** `named`'s data (3g): what the provisional ids of a series became. */
interface Named {
  series: string
  ids: { from: number; to: CharId; count: number }[]
}

/** What a window typed of the text it was to type. */
export interface Typed {
  /** The characters the device took, from the first on. */
  text: string
  /** Whether the device answered that the last character it took waits behind another's claim. */
  waiting: boolean
  /** The error code that refused the next character; `null` when every character was taken. */
  refused: string | null
}

/** A request the device refused, with protocol 4's error code (D3005). */
export class Refusal extends Error {
  constructor(
    message: string,
    readonly code: string,
  ) {
    super(message)
  }
}

/** What a scripted window needs of its device: a harness device, or a VM's claudia. */
export interface WindowOwner {
  readonly name: string
  /** Whose device it is: who signs in. */
  readonly author: string
  /** The address of its page. */
  readonly url: string
}

/** Signs `user` in on `device` to the document `doc`, which is locked since its program started: nothing can read it before, the debug route
 *  neither. The person whose device it is, unless a test names another. */
export async function unlock(device: WindowOwner, doc: string, user = device.author): Promise<void> {
  const window = await ScriptedWindow.open(device, doc, `${user}'s window`, { user })
  window.close()
}

/** A window on a device, scripted over protocol 4. */
export class ScriptedWindow {
  /** Every event the window was sent, in order. */
  readonly events: WindowEvent[] = []
  /** Where its caret is: after this character, or at the head of the text for `null`. */
  caret: CharId | null = null
  private nextId = 1
  private readonly answers = new Map<number, (answer: AnswerFrame) => void>()
  private closed = false
  /** The document's id, once welcomed. */
  private welcomedTo = ''
  /** Whether the device counted itself apart when it welcomed the window (D3129). */
  private apartWhenWelcomed = false
  /** Whether a connection of the document had caught up when the device welcomed the window (D3164). */
  private connectedWhenWelcomed = false

  private constructor(
    readonly name: string,
    private readonly socket: WebSocket,
  ) {
    socket.onmessage = (message: MessageEvent<string>) => { this.received(message.data); }
    socket.onclose = () => {
      this.closed = true
    }
  }

  /** The document the window is on. */
  get doc(): string {
    return this.welcomedTo
  }

  /** Opens a window on `device` for the document `doc`, or creates a document for `'new'`, as `name` for messages: the person
   *  whose device it is signs in. `more` is put into its hello, such as the new document's name, or the one-time code of
   *  somebody just invited. */
  static async open(device: WindowOwner, doc: string, name: string, more: Record<string, unknown> = {}): Promise<ScriptedWindow> {
    const socket = new WebSocket(`${device.url.replace(/^http/, 'ws')}/api/docs/${doc}/ws`)
    await new Promise<void>((opened, failed) => {
      socket.onopen = () => { opened(); }
      socket.onerror = () => { failed(new Error(`${name} could not open its socket on ${device.name}`)); }
    })
    const window = new ScriptedWindow(name, socket)
    const welcome = (await window.request('hello', { ...helloOf(device.author, doc === 'new'), ...more })) as {
      doc: string
      apart: boolean
      connected: boolean
    }
    window.welcomedTo = welcome.doc
    window.apartWhenWelcomed = welcome.apart
    window.connectedWhenWelcomed = welcome.connected
    return window
  }

  /** The paragraphs' texts the window is shown now. `paragraphs` ends the window's live session first (D3120), so a
   *  test reads it only where ending the session is what it wants. */
  async texts(): Promise<string[]> {
    return (await this.paragraphs()).map((paragraph) => paragraph.chunks.map((chunk) => chunk.text).join(''))
  }

  /** Moves the caret to the end of paragraph `index` (counted from 0, negative from the end), and tells the device so
   *  with `look`; ends the live session, as `texts` does. */
  async caretAtEndOf(index: number): Promise<void> {
    const paragraphs = await this.paragraphs()
    const paragraph = paragraphs.at(index)
    if (!paragraph) throw new Error(`${this.name} shows no paragraph ${String(index)}`)
    const last = paragraph.chunks.at(-1)
    this.caret = last ? [last.series, last.start + scalarValues(last.text) - 1] : paragraph.id
    await this.request('look', { at: this.caret })
  }

  /** Types `text` at the caret, a character at a time, each once the one before it is answered; `\n` starts a
   *  paragraph, as the paragraph break the web client sends for Enter (D3111). Stops at the first character refused,
   *  as a person stops who is told the words are held. */
  async type(text: string): Promise<Typed> {
    const typed: Typed = { text: '', waiting: false, refused: null }
    for (const character of text) {
      try {
        const done = (await this.request('replace_text', { after: this.caret, text: character === '\n' ? PARAGRAPH_BREAK : character })) as {
          cursor: CharId
          waiting: boolean
        }
        this.caret = done.cursor
        typed.text += character
        typed.waiting = done.waiting
      } catch (error) {
        if (!(error instanceof Refusal)) throw error
        typed.refused = error.code
        return typed
      }
    }
    return typed
  }

  /** Deletes the text of paragraph `index` (counted from 0), as a person who selects it and presses Delete. */
  async deletesTextOf(index: number): Promise<void> {
    const paragraph = (await this.paragraphs())[index]
    const [first, last] = [paragraph?.chunks[0], paragraph?.chunks.at(-1)]
    if (!paragraph || !first || !last) throw new Error(`${this.name} shows no text in paragraph ${String(index)}`)
    const range = { from: [first.series, first.start], to: [last.series, last.start + scalarValues(last.text) - 1] }
    await this.request('replace_text', { after: paragraph.id, remove: range, text: '' })
    this.caret = paragraph.id
  }

  /** The names in the notes that both texts came together (D3218), as the device lists them for a window just opened. */
  async cameTogetherWith(): Promise<string[]> {
    const branches = (await this.request('branches')) as { label: string; together?: boolean }[]
    return branches.filter((branch) => branch.together).map((branch) => branch.label)
  }

  /** Whether the device counts itself apart, as it told the window last (D3129): what shows the "Not connected" bar. */
  get isApart(): boolean {
    return this.lastConnected()?.apart ?? this.apartWhenWelcomed
  }

  /** Whether a connection of the document has caught up, as the device told the window last (D3164): what lights the
   *  indicator. */
  get isConnected(): boolean {
    return this.lastConnected()?.connected ?? this.connectedWhenWelcomed
  }

  private lastConnected(): { connected: boolean; apart: boolean } | undefined {
    return this.events.findLast((event) => event.event === 'connected')?.data as { connected: boolean; apart: boolean } | undefined
  }

  /** Whether the window was sent the event `name`. */
  wasSent(name: string): boolean {
    return this.events.some((event) => event.event === name)
  }

  /** Closes the window's socket, as a person closes the tab. */
  close(): void {
    this.socket.close()
  }

  /** Sends `method` with `params` and resolves with its result; rejects with a refusal or when no answer comes. */
  async request(method: string, params: object = {}): Promise<unknown> {
    if (this.closed) throw new Error(`${this.name}'s socket is closed`)
    const id = this.nextId++
    const within = method === 'hello' ? HELLO_MS : ANSWER_MS
    const answered = new Promise<AnswerFrame>((answer, failed) => {
      const timer = setTimeout(() => { failed(new Error(`${this.name}: no answer to ${method} within ${String(within)} ms`)); }, within)
      this.answers.set(id, (frame) => {
        clearTimeout(timer)
        answer(frame)
      })
    })
    this.socket.send(JSON.stringify({ id, method, params }))
    const answer = await answered
    if (!answer.ok) throw new Refusal(`${this.name}: ${method} refused: ${JSON.stringify(answer.error)}`, answer.error?.code ?? '')
    return answer.result
  }

  private async paragraphs(): Promise<TextParagraph[]> {
    return ((await this.request('paragraphs')) as { paragraphs: TextParagraph[] }).paragraphs
  }

  private received(text: string): void {
    const frame = JSON.parse(text) as Partial<AnswerFrame & WindowEvent>
    if (typeof frame.event === 'string') {
      this.events.push({ event: frame.event, data: frame.data })
      if (frame.event === 'named') this.rename(frame.data as Named)
    } else if (typeof frame.id === 'number') {
      this.answers.get(frame.id)?.(frame as AnswerFrame)
      this.answers.delete(frame.id)
    }
  }

  /** The caret's character, a provisional id of a session that ended, gets its real id. */
  private rename({ series, ids }: Named): void {
    const caret = this.caret
    if (!caret || caret[0] !== series) return
    const entry = ids.find(({ from, count }) => caret[1] >= from && caret[1] < from + count)
    if (entry) this.caret = [entry.to[0], entry.to[1] + caret[1] - entry.from]
  }
}

/** How many Unicode scalar values `text` holds, as protocol 4 counts characters (D3123): code points, not UTF-16 units. */
function scalarValues(text: string): number {
  // eslint-disable-next-line @typescript-eslint/no-misused-spread -- code points are what D3123 counts
  return [...text].length
}
