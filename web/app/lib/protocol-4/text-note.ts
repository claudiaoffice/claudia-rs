// The note a composes window shows next to its caret about the text (D3120, D3134): who holds the words where
// typing was refused, that typing waits for new keys (D3276), or what was lost. The note that someone holds the words goes after a few seconds
// (`one-device.feature`); the others stay until the next key or click, as they tell of something lost.
import type { User } from '../protocol-4.generated'

/** What the window says next to its caret about the text: an edit refused where someone holds the words (`own` for
 *  this device's other window; `user` null for someone not known by name), an edit refused until new keys come, the text loaded again after it
 *  went out of step, edits dropped as the socket went before they were answered, or a text that could not be loaded. */
export type TextNote = { kind: 'held'; user: User | null; own: boolean } | { kind: 'waits_for_keys' } | { kind: 'reloaded' } | { kind: 'dropped' } | { kind: 'stuck' }

/** How long a note that goes by itself stays: "for a few seconds" (D3134); a look that needs the owner's eye. */
export const NOTE_MS = 4000

/** Waits `ms`; tests move the time by hand instead (coding standards §2). */
export type Sleep = (ms: number) => Promise<void>

/** The browser's clock. */
export const clockSleep: Sleep = (ms) => new Promise((done) => setTimeout(done, ms))

/** Shows `note` for `NOTE_MS`; a newer note is not cleared by this one's time. */
export function noteForAWhile(state: { note: TextNote | null }, note: TextNote, sleep: Sleep): void {
  state.note = note
  const shown = state.note
  void sleep(NOTE_MS).then(() => {
    if (state.note === shown) state.note = null
  })
}
