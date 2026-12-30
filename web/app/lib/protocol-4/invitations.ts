// Who may work on a document of the person's own device (Taiga #1214, D3195): the list, inviting somebody with a one-time code,
// and what the person is told once they are out themselves.
import { translate as t } from '../i18n'
import type { RosterEntry, Welcome, WhyOut } from '../protocol-4.generated'
import { Refused } from './framing'
import type { WindowSocket } from './window-socket'

/** The part of a window's state this module keeps. */
export interface InvitationsState {
  /** Counts what the device told of the people of the document: a list shown is asked for anew. */
  peopleChanges: number
  /** Why the person is out of the document; `null` when they are its user. */
  out: WhyOut | null
}

export const noInvitations = (): InvitationsState => ({ peopleChanges: 0, out: null })

/** What inviting gave: the code to pass on, or why there is none. */
export type Invited = { code: string } | { taken: true } | { refused: string }

/** What the Share window asks of a device. */
export interface DevicePeople {
  /** Everybody on the list, the first owner first; `null` when the device doesn't answer. */
  list(): Promise<RosterEntry[] | null>
  /** Invites somebody new, who may edit or only look. */
  invite(name: string, role: 'editor' | 'viewer'): Promise<Invited>
  /** Makes a new code for somebody invited: the older ones stop working. */
  newCode(name: string): Promise<Invited>
}

export class Invitations implements DevicePeople {
  readonly actions = ['file.manage.share'] as const

  constructor(
    private state: InvitationsState,
    /** The socket the window is open on; it throws while there is none. */
    private socket: () => WindowSocket,
  ) {}

  welcome(welcome: Welcome, socket: WindowSocket): void {
    this.state.out = welcome.out ?? null
    this.state.peopleChanges++
    socket.on('roster_changed', () => void this.state.peopleChanges++)
    socket.on('out', ({ why }) => (this.state.out = why))
  }

  async list(): Promise<RosterEntry[] | null> {
    try {
      return await this.socket().request('roster', {})
    } catch {
      return null
    }
  }

  invite(name: string, role: 'editor' | 'viewer'): Promise<Invited> {
    return invited(() => this.socket().request('add_user', { user: name, role }))
  }

  newCode(name: string): Promise<Invited> {
    return invited(() => this.socket().request('new_code', { user: name }))
  }
}

async function invited(ask: () => Promise<{ code: string }>): Promise<Invited> {
  try {
    return { code: (await ask()).code }
  } catch (error) {
    const code = error instanceof Refused ? error.code : null
    if (code === 'name_taken') return { taken: true }
    if (code === 'bad_request') return { refused: t('A name has at most {n} characters.', { n: 200 }) }
    // They came in with the older code meanwhile.
    if (code === 'not_found') return { refused: t('They have opened the document by now and need no new code.') }
    return { refused: t('No code could be made. Try again.') }
  }
}

/** What the window says once the person is out of the document called `name`, whose owner is `owner`. */
export function outWords(why: WhyOut, name: string, owner: string | null): { title: string; says: string[] } {
  const copy =
    owner === null
      ? t('What you wrote doesn’t reach the others. Copy the text from here, then ask for a new code.')
      : t('What you wrote doesn’t reach the others. Copy the text from here, then ask {owner} for a new code.', { owner })
  switch (why) {
    case 'code_used_twice':
      return { title: t('Your code was used twice'), says: [t('Your code for “{name}” was used on two devices, so claudia let neither in. You can’t type any further.', { name }), copy] }
    case 'code_used_by_another':
      return { title: t('Someone else used your code'), says: [t('Your code for “{name}” had already been used on another device, so claudia didn’t let you in. You can’t type any further.', { name }), copy] }
    case 'code_replaced':
      return { title: t('Your code was replaced'), says: [t('There is a newer code for “{name}”, so yours no longer counts. You can’t type any further.', { name }), copy] }
  }
}
