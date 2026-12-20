// What a composes window marks over its text, read from what its device told it (Taiga #1056): the previews (D3133) and
// the held words, each with who it is of. The one place that reads them, so that a shape the device sends differently
// changes this file only. A user null, or this window's own name, is this device's other window ("her in another
// window", D3120); a person without a name cannot be told from another, so a nameless lock is someone else's.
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
  return {
    held: locksOf(state).flatMap((lock) => lock.char_ranges.map((char_range) => ({ holder: holder(lock.user), char_range }))),
    previews: state.previews.map((preview) => ({ ...preview, holder: holder(preview.user) })),
    carets: [],
  }
}

function holderOf(state: PeopleState, me: MarkingWindow, user: User | null): MarkHolder {
  const own = user === null || (user !== '' && user === me.user)
  const name = own ? me.user : user
  const color = state.people.find((person) => person.user === name)?.color ?? (own ? me.color : UNKNOWN_COLOUR)
  return own ? { kind: 'own', color } : { kind: 'person', user: user!, color }
}
