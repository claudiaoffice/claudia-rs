// The steps of this window that wait behind someone's words (D3134, design skeleton §2.5, D3012): while one waits, its
// words are marked and a note says for whom; once it went in, a short note to its author, and one to the person whose
// words it waited for. `waiting` does not say which words are the step's: they are those the `named` right before it
// gave, as a session that lost its lock is ended, named, then left waiting (D3107). Between two windows of one device
// no step waits (the device refuses with `locked`), so this shows only across devices.
import type { CharRange, NamedEvent, StepId, User, Welcome } from '../protocol-4.generated'
import { clockSleep, NOTE_MS, type Sleep } from './text-note'
import type { WindowSocket } from './window-socket'

/** A note on a step: it waits behind `user`'s words, it waited and went in, or `user`'s step waited for this window's
 *  words and went in. `user` null: someone the device does not know by name, on another device. */
export interface StepNote {
  kind: 'waiting' | 'released' | 'other_waited'
  step: StepId
  user: User | null
}

/** Words of a step that waits behind `user`'s words, by real ids. */
export interface PendingWords {
  step: StepId
  user: User | null
  char_range: CharRange
}

/** The part of a window's state this module keeps. */
export interface PendingStepsState {
  stepNotes: StepNote[]
  /** The words of the steps that wait, until they are released. */
  pendingWords: PendingWords[]
}

/** No notes: the state before the first welcome. */
export function emptyPendingSteps(): PendingStepsState {
  return { stepNotes: [], pendingWords: [] }
}

/** The characters a `named` gave real ids, as ranges. */
function namedRanges(named: NamedEvent): CharRange[] {
  return named.ids.map(({ to, count }) => ({ from: to, to: [to[0], to[1] + count - 1] }))
}

/** Keeps the notes on steps from `waiting`, `released` and `other_waited`. */
export class PendingSteps {
  private sleep: Sleep
  /** The characters the last `named` gave ids, while nothing else came after it. */
  private lastNamed: CharRange[] = []

  constructor(
    private state: PendingStepsState,
    options: { sleep?: Sleep } = {},
  ) {
    this.sleep = options.sleep ?? clockSleep
  }

  /** A welcome: what was known may be out of date, as a release may have come while the window was away, so it goes. */
  welcome(_welcome: Welcome, socket: WindowSocket): void {
    this.state.stepNotes = []
    this.state.pendingWords = []
    this.lastNamed = []
    socket.on('named', (named) => {
      this.lastNamed = namedRanges(named)
    })
    socket.on('text', () => {
      this.lastNamed = [] // a text between them: the named may not be the waiting step's
    })
    socket.on('waiting', ({ step, held_by }) => {
      this.state.stepNotes.push({ kind: 'waiting', step, user: held_by })
      this.state.pendingWords.push(...this.lastNamed.map((char_range) => ({ step, user: held_by, char_range })))
      this.lastNamed = []
    })
    socket.on('released', ({ step }) => {
      const waited = this.state.stepNotes.find((note) => note.kind === 'waiting' && note.step === step)
      this.state.stepNotes = this.state.stepNotes.filter((note) => note !== waited)
      this.state.pendingWords = this.state.pendingWords.filter((words) => words.step !== step)
      this.forAWhile({ kind: 'released', step, user: waited?.user ?? null })
    })
    socket.on('other_waited', ({ step, user }) => this.forAWhile({ kind: 'other_waited', step, user }))
  }

  private forAWhile(note: StepNote) {
    this.state.stepNotes.push(note)
    const shown = this.state.stepNotes.at(-1)
    void this.sleep(NOTE_MS).then(() => {
      this.state.stepNotes = this.state.stepNotes.filter((n) => n !== shown)
    })
  }
}
