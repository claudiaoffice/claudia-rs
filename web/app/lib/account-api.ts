// Who may work on a document, and one's own place in it (D448): sharing, roles, the roster, one's own password, leaving
// and handing the document over. Every app has these alike; `BaseSession` offers them as `session.account`.
import { translate as t } from './i18n'
import { ProtocolError, type Call, type LinkLike } from './protocol'

/** What the account calls need of the session. */
export interface AccountHost {
  /** Ask for something; `false` after telling the person why not. */
  attempt<T>(...call: Call): Promise<T | false>
  /** The connection, for an answer the caller says in its own words. */
  link(): LinkLike
  /** Open the connection again, so a role the server just changed takes effect. */
  reconnect(): Promise<void>
}

export class AccountApi {
  constructor(private readonly host: AccountHost) {}

  private async asked(...call: Call): Promise<boolean> {
    return (await this.host.attempt<unknown>(...call)) !== false
  }

  /** Owners: let `name` in with `password`, as an editor or a viewer. */
  async addUser(name: string, password: string, role: 'editor' | 'viewer'): Promise<boolean> {
    return this.asked('add_user', { name, password, role })
  }

  /** Owners: give `name` the role `editor` or `viewer`. Lowering an editor renews the document's history and chat keys
   *  (`renewed`). `false` after telling the person why not. */
  async changeRole(name: string, role: 'editor' | 'viewer'): Promise<{ user: string; role: string; renewed: boolean } | false> {
    return await this.host.attempt<{ user: string; role: string; renewed: boolean }>('change_role', { name, role })
  }

  /** Owners: take `name` out of the document and renew the keys she held. `false` after telling the person why not. */
  async removePerson(name: string): Promise<boolean> {
    return this.asked('remove_person', { name })
  }

  /** Everybody who may log in to this document, not just who is connected now, in the order they were added. */
  async roster(): Promise<{ user: string; role: string }[] | false> {
    return await this.host.attempt<{ user: string; role: string }[]>('roster')
  }

  /** Choose a new password for this document, confirming it with the current one (D448). Only your own: everybody
   * else keeps theirs. `true`, or what went wrong in words fit for the dialog that asked (it says it there, not in a
   * notice behind it). */
  async changePassword(oldPassword: string, newPassword: string): Promise<true | string> {
    try {
      await this.host.link().request('change_password', { old_password: oldPassword, new_password: newPassword })
      return true
    } catch (error) {
      return error instanceof ProtocolError ? error.message : t('Something went wrong.')
    }
  }

  /** Remove yourself, confirming it with your own current password. `false` after telling the person why not
   * (a wrong password, or being the document's only owner). */
  async leave(password: string): Promise<boolean> {
    return this.asked('leave', { password })
  }

  /** Owners: ask `name` (who must already be an editor) to become the owner instead, confirming it with your own
   * current password. They accept with `acceptOwner`. */
  async proposeOwner(name: string, password: string): Promise<boolean> {
    return this.asked('propose_owner', { name, password })
  }

  /** Accept an ownership proposed to you, confirming it with your own current password. Reconnects on success, so
   * the server recognises you as the owner for the rest of this session. */
  async acceptOwner(password: string): Promise<boolean> {
    const done = await this.host.attempt<unknown>('accept_owner', { password })
    if (done !== false) await this.host.reconnect()
    return done !== false
  }
}
