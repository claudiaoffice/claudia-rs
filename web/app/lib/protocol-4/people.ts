// Who is on the document with this window, where they are, and what they lock (Taiga #1048; design skeleton §2.3):
// kept from the welcome and protocol 4's events. Drawing carets, locks and previews is #1056's; this keeps what it draws.
import type { CharRange, ConnectionId, HeldWords, Person, Preview, Region, User, Welcome, WindowPlace } from '../protocol-4.generated'
import type { WindowSocket } from './window-socket'

/** Where a person is, and whether they lock it (protocol 4's `presence`). */
export interface PersonPresence {
  regions: Region[]
  locked: boolean
}

/** The part of a window's state this module keeps. */
export interface PeopleState {
  /** The other windows on the document, this device's and others'. */
  people: Person[]
  /** Where each person is, by name; nobody who shows nothing. */
  presence: Record<User, PersonPresence>
  /** What people type in the words they hold, until it becomes a step: the whole set the device sent last (D3133). */
  previews: Preview[]
  /** The words others hold, as the device sent them last (D3107); `own_window` marks this device's other window. */
  held: HeldWords[]
  /** Where the device's other windows are, as it sent them last (D3107). */
  places: WindowPlace[]
}

/** Words someone locks, for the window to refuse typing in (D3120): `own` for this device's other window; `user` null
 *  for someone whose name is not known here. */
export interface Lock {
  user: User | null
  own: boolean
  char_ranges: CharRange[]
}

/** Nobody here yet: the state before the first welcome. */
export function emptyPeople(): PeopleState {
  return { people: [], presence: {}, previews: [], held: [], places: [] }
}

/** Every lock on the text: the one place the window reads them from, whatever the device sends them as. Held words
 *  are refused from the character before them, as nothing may be typed right after it either (D3107); peers' locks
 *  come as locked presence until the device sends theirs as held words too. */
export function locksOf(state: PeopleState): Lock[] {
  const held = state.held.flatMap(({ user, own_window, after, char_range }) => {
    const from = after ?? char_range?.from
    const to = char_range?.to ?? after
    return from && to ? [{ user, own: own_window, char_ranges: [{ from, to }] }] : []
  })
  const peers = Object.entries(state.presence)
    .filter(([, presence]) => presence.locked)
    .map(([user, presence]) => ({ user, own: false, char_ranges: presence.regions.flatMap((region) => ('text' in region ? [region.text] : [])) }))
    .filter((lock) => lock.char_ranges.length > 0)
  return [...held, ...peers]
}

/** Keeps who is on the document, where each person is, their locks and previews, from each welcome and the events
 *  `joined`, `left` and `ephemeral`; and tells the device where this window is. */
export class People {
  private socket: WindowSocket | null = null

  constructor(private state: PeopleState) {}

  /** A welcome, the first or after connecting again: what the device says now replaces what was known. */
  welcome(welcome: Welcome, socket: WindowSocket): void {
    const s = this.state
    this.socket = socket
    s.people = welcome.people.map((person) => ({ ...person }))
    s.presence = {}
    s.previews = []
    s.held = []
    s.places = []
    for (const entry of welcome.presence) this.presenceOf(entry.user, entry)
    socket.on('joined', (person) => this.joined(person))
    socket.on('left', ({ id, user }) => this.left(id, user))
    socket.on('ephemeral', (event) => {
      if (event.kind === 'presence') this.presenceOf(event.sender, event.data)
    })
    socket.on('previews', ({ items }) => {
      s.previews = items.map((item) => ({ ...item }))
    })
    socket.on('held', ({ items }) => {
      s.held = items.map((item) => ({ ...item }))
    })
    socket.on('people', ({ items }) => {
      s.places = items.map((item) => ({ ...item }))
    })
  }

  /** Tell the others where this window is (protocol 4's `presence`). */
  async show(regions: Region[]): Promise<void> {
    await this.socket?.request('presence', { regions })
  }

  private joined(person: Person) {
    if (!this.state.people.some((p) => p.id === person.id)) this.state.people.push({ ...person })
  }

  private left(id: ConnectionId, user: User) {
    const s = this.state
    s.people = s.people.filter((p) => p.id !== id)
    if (s.people.some((p) => p.user === user)) return // another of their windows is still here
    delete s.presence[user]
  }

  private presenceOf(user: User, entry: PersonPresence) {
    const s = this.state
    if (entry.regions.length === 0) {
      delete s.presence[user]
      return
    }
    s.presence[user] = { regions: [...entry.regions], locked: entry.locked }
  }
}
