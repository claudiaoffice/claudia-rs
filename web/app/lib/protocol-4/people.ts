// Who is on the document with this window, where they are, and what they lock (Taiga #1048; design skeleton §2.3):
// kept from the welcome and protocol 4's events. Drawing carets, locks and previews is #1056's; this keeps what it draws.
import type { CharRange, ConnectionId, Person, PreviewData, Region, User, Welcome } from '../protocol-4.generated'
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
  /** What each person who locks words types there, by name, until it becomes a step. */
  previews: Record<User, PreviewData>
}

/** Words someone locks, for the window to mark and to refuse typing in (D3120). */
export interface Lock {
  user: User
  char_ranges: CharRange[]
}

/** Nobody here yet: the state before the first welcome. */
export function emptyPeople(): PeopleState {
  return { people: [], presence: {}, previews: {} }
}

/** Every lock on the text: the one place the window reads them from, whatever the device sends them as. */
export function locksOf(state: PeopleState): Lock[] {
  return Object.entries(state.presence)
    .filter(([, presence]) => presence.locked)
    .map(([user, presence]) => ({ user, char_ranges: presence.regions.flatMap((region) => ('text' in region ? [region.text] : [])) }))
    .filter((lock) => lock.char_ranges.length > 0)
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
    s.previews = {}
    for (const entry of welcome.presence) this.presenceOf(entry.user, entry)
    socket.on('joined', (person) => this.joined(person))
    socket.on('left', ({ id, user }) => this.left(id, user))
    socket.on('ephemeral', (event) => {
      if (event.kind === 'presence') this.presenceOf(event.sender, event.data)
      else if (event.kind === 'preview') this.preview(event.sender, event.data)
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
    delete s.previews[user]
  }

  private presenceOf(user: User, entry: PersonPresence) {
    const s = this.state
    if (entry.regions.length === 0) {
      delete s.presence[user]
      delete s.previews[user]
      return
    }
    s.presence[user] = { regions: [...entry.regions], locked: entry.locked }
    if (!entry.locked) delete s.previews[user] // a preview lives only while its words are locked
  }

  private preview(user: User, preview: PreviewData) {
    this.state.previews[user] = { ...preview }
  }
}
