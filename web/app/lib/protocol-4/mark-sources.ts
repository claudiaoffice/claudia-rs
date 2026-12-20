// What a composes window marks over its text, read from what its device told it (D3134): the previews (D3133), the held
// words and where the other windows are (D3107), and peers' locks as locked presence until the device sends theirs too,
// each with who it is of. The one place that reads them, so that a shape the device sends differently
// changes this file only. This device's other window ("her in another window", D3120) is read from `own_window` alone
// (D3107, D3133, D3134); a `user` null is someone on another device whose name is not known (D3130).
import type { User } from '../protocol-4.generated'
import { locksOf, type PeopleState } from './people'
import type { PendingWords } from './pending-steps'
import type { MarkUser, MarkSources } from './window-marks'

/** The colour of someone not in the list of who is here. */
const UNKNOWN_COLOUR = 'var(--muted)'

/** This window, as far as the marks need it. */
export interface MarkingWindow {
  user: User
  color: string
}

/** The marks of `state` as this window draws them. */
export function markSourcesOf(state: PeopleState & { pendingWords?: PendingWords[] }, me: MarkingWindow): MarkSources {
  const by = (user: User | null, own: boolean, connection?: string) => markUserOf(state, me, { user, own, connection })
  const held = state.held.flatMap((words) => (words.char_range ? [{ by: by(words.user, words.own_window), char_range: words.char_range }] : []))
  const peers = locksOf({ ...state, held: [] }).flatMap((lock) => lock.char_ranges.map((char_range) => ({ by: by(lock.user, lock.own), char_range })))
  const places = state.places
  return {
    held: [...held, ...peers],
    previews: state.previews.map((preview) => ({ ...preview, by: by(preview.user, preview.own_window) })),
    carets: places.flatMap((place) => (place.caret ? [{ key: place.id, by: by(place.user, place.own_window, place.id), after: place.caret.after }] : [])),
    selections: places.flatMap((place) => (place.selection ? [{ by: by(place.user, place.own_window, place.id), char_range: place.selection }] : [])),
    pending: (state.pendingWords ?? []).map((words) => ({ by: by(words.user, false), char_range: words.char_range })),
  }
}

/** Who a mark is of, and its colour: this window's own for its other window, as one author has one colour; a window's
 *  by its connection where the device names it (`people`); else by name, as held words and previews name no window. */
function markUserOf(state: PeopleState, me: MarkingWindow, of: { user: User | null; own: boolean; connection?: string }): MarkUser {
  if (of.own) return { kind: 'own', color: me.color }
  const person = of.connection === undefined ? state.people.find((p) => p.user === of.user) : state.people.find((p) => String(p.id) === of.connection)
  return { kind: 'user', user: of.user, color: person?.color ?? UNKNOWN_COLOUR }
}
