// The notes on steps that wait behind someone's words (Taiga #1056, design skeleton §2.5, D3012): while a step of this
// window waits, that it waits and for whom; once it went in, a short note to its author, and one to the person whose
// words it waited for. Between two windows of one device no step waits (the device refuses with `locked`), so this
// shows only across devices; the words themselves are not marked, as `waiting` does not say which they are (D3134).
import type { StepId, User, Welcome } from '../protocol-4.generated'
import { clockSleep, NOTE_MS, type Sleep } from './text-note'
import type { WindowSocket } from './window-socket'

/** A note on a step: it waits behind `user`'s words, it waited and went in, or `user`'s step waited for this window's
 *  words and went in. `user` null: someone the device does not know by name, on another device. */
export interface StepNote {
  kind: 'waiting' | 'released' | 'other_waited'
  step: StepId
  user: User | null
}

/** The part of a window's state this module keeps. */
export interface PendingStepsState {
  stepNotes: StepNote[]
}

/** No notes: the state before the first welcome. */
export function emptyPendingSteps(): PendingStepsState {
  return { stepNotes: [] }
}

/** Keeps the notes on steps from `waiting`, `released` and `other_waited`. */
export class PendingSteps {
  private sleep: Sleep

  constructor(
    private state: PendingStepsState,
    options: { sleep?: Sleep } = {},
  ) {
    this.sleep = options.sleep ?? clockSleep
  }

  /** A welcome: what was known may be out of date, as a release may have come while the window was away, so it goes. */
  welcome(_welcome: Welcome, socket: WindowSocket): void {
    this.state.stepNotes = []
    socket.on('waiting', ({ step, held_by }) => this.state.stepNotes.push({ kind: 'waiting', step, user: held_by }))
    socket.on('released', ({ step }) => {
      const waited = this.state.stepNotes.find((note) => note.kind === 'waiting' && note.step === step)
      this.state.stepNotes = this.state.stepNotes.filter((note) => note !== waited)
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
