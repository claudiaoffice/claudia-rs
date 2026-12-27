// The lines of the history a composes window shows (E18.2, D3119): what the device's `log` gave at the last welcome, and
// each step it told of since.
import type { CommandEvent, LogEntry, StepId, Welcome } from '../protocol-4.generated'
import type { WindowSocket } from './window-socket'

/** One step's line. `author` is null for someone whose name is not known here. */
export type HistoryLine = Pick<LogEntry, 'step' | 'author' | 'origin' | 'time' | 'description'>

/** The part of a window's state this module keeps. */
export interface HistoryLogState {
  /** The lines, oldest first, each step once. */
  historyLines: HistoryLine[]
}

/** How many lines a window asks for: the most `log` gives. */
const LINES = 5000

/** No line yet: the state before the first answer. */
export function emptyHistoryLog(): HistoryLogState {
  return { historyLines: [] }
}

/** Keeps the lines from each welcome's `log` and the `command` events after it. */
export class HistoryLog {
  /** The request for the lines whose answer is waited for, and what came since it was sent: the answer may have been
   *  given before or after. */
  private asked: { since: HistoryLine[] } | null = null

  constructor(private state: HistoryLogState) {}

  /** A welcome, the first or after connecting again: the lines known stay until the device gives them anew. */
  welcome(welcome: Welcome, socket: WindowSocket): void {
    if (welcome.role === 'viewer') return // who may only look gets no history
    socket.on('command', (event) => this.add(lineOf(event)))
    // whoever joins brings their name, which the lines of theirs may have lacked (D3130)
    socket.on('joined', () => {
      if (this.state.historyLines.some((line) => line.author === null)) void this.ask(socket)
    })
    // what somebody wrote who is out since has no line any more (D3197)
    socket.on('roster_changed', () => void this.ask(socket))
    void this.ask(socket)
  }

  private async ask(socket: WindowSocket): Promise<void> {
    const asked = { since: [] as HistoryLine[] }
    this.asked = asked
    let lines: LogEntry[]
    try {
      lines = await socket.request('log', { limit: LINES })
    } catch {
      if (this.asked === asked) this.asked = null
      return // the socket is gone, and the next welcome asks again; the lines known stay
    }
    if (this.asked !== asked) return // asked again since, here or on a newer socket
    this.asked = null
    this.state.historyLines = withNamesKnown(lines, this.state.historyLines)
    for (const line of asked.since) this.add(line)
  }

  private add(line: HistoryLine | null): void {
    if (!line) return
    this.asked?.since.push(line)
    const lines = this.state.historyLines
    if (!has(lines, line.step)) lines.push(line)
  }
}

/** Whether `lines` have the step, looked for from the newest. */
function has(lines: HistoryLine[], step: StepId): boolean {
  return lines.findLastIndex((line) => line.step === step) >= 0
}

/** `lines` with the names `known` has where they have none: a device forgets the name of someone who is gone (D3119),
 *  and the window that showed it goes on showing it. */
function withNamesKnown(lines: HistoryLine[], known: HistoryLine[]): HistoryLine[] {
  const names = new Map(known.map(({ step, author }) => [step, author]))
  return lines.map((line) => (line.author === null ? { ...line, author: names.get(line.step) ?? null } : line))
}

/** The event's line; none for a viewer, who is told only that there was a step. */
function lineOf(event: CommandEvent): HistoryLine | null {
  if (!('description' in event)) return null
  const { step, author, origin, time, description } = event
  return { step, author, origin, time, description }
}
