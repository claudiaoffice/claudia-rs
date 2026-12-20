// What a composes window marks over its text, read from what its device told it (Taiga #1056): the previews (D3133), the
// held words and where the other windows are (D3107), and peers' locks as locked presence until #1061, each with who it
// is of. The one place that reads them, so that a shape the device sends differently
// changes this file only. A user null, or this window's own name, is this device's other window ("her in another
// window", D3120); a person without a name cannot be told from another, so a nameless lock is someone else's (D3134).
import type { User } from '../protocol-4.generated'
import { locksOf, type PeopleState } from './people'
import type { MarkHolder, MarkSources } from './window-marks'

/** The colour of someone not in the list of who is here. */
const UNKNOWN_COLOUR = 'var(--muted)'

/** This window, as far as the marks need it. */
export interface MarkingWindow {
  user: User
  color: string
}

/** The marks of `state` as this window draws them. */
export function markSourcesOf(state: PeopleState, me: MarkingWindow): MarkSources {
  const holder = (user: User | null) => holderOf(state, me, user)
  const held = state.held.flatMap((words) => (words.char_range ? [{ holder: holder(words.user), char_range: words.char_range }] : []))
  const peers = locksOf({ ...state, held: [] }).flatMap((lock) => lock.char_ranges.map((char_range) => ({ holder: holder(lock.user), char_range })))
  return {
    held: [...held, ...peers],
    previews: state.previews.map((preview) => ({ ...preview, holder: holder(preview.user) })),
    carets: state.places.flatMap((place) => (place.caret ? [{ key: place.id, holder: holder(place.user), after: place.caret.after }] : [])),
    selections: state.places.flatMap((place) => (place.selection ? [{ holder: holder(place.user), char_range: place.selection }] : [])),
  }
}

function holderOf(state: PeopleState, me: MarkingWindow, user: User | null): MarkHolder {
  const own = user === null || (user !== '' && user === me.user)
  const name = own ? me.user : user
  const color = state.people.find((person) => person.user === name)?.color ?? (own ? me.color : UNKNOWN_COLOUR)
  return own ? { kind: 'own', color } : { kind: 'person', user: user!, color }
}
