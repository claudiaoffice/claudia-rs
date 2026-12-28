// What a window knows of the document's other devices (Taiga #1048): whether the device is connected to them, for the
// connection indicator (D3164); whether it is apart, for the "Not connected to other devices" bar (D3129); and the
// note that someone else also wrote while the devices were apart (the owner's Q7, 2026-12-18: protocol 4's
// `offline_branch` about the other's branch), and `branches` after each welcome so that it survives a reload (Taiga
// #1063).
import type { Branch, BranchId, User, Welcome } from '../protocol-4.generated'
import type { WindowSocket } from './window-socket'

/** Someone else's branch, written while apart, that main does not have (#1099): the note names them by its label. */
export interface AlsoWrote {
  branch: BranchId
  /** Their name, from their presence, or the device's words for "another device" when none was known. */
  name: string
  /** Whether it is this window's own person, who wrote on another device of theirs (D3207): a name is one user's in a document. */
  own: boolean
  /** Whether both texts are together in the document already, as after this person had removed the last place that has it (D3218). */
  together: boolean
}

/** The part of a window's state this module keeps. */
export interface OtherDevicesState {
  /** Whether one of the document's connections to other devices has caught up (D3164). */
  connected: boolean
  /** Whether the device counts itself apart (Q1: no connection caught up for 1 s, after it met another device);
   *  never with `connected`. A lone device that never met another is neither. */
  apart: boolean
  /** The branches others wrote while apart, newest last; each one's note stays while the window is open. */
  alsoWrote: AlsoWrote[]
}

/** Not connected, not apart, no note: the state before the first welcome. */
export function emptyOtherDevices(): OtherDevicesState {
  return { connected: false, apart: false, alsoWrote: [] }
}

/** Whether the window shows the "Not connected to other devices" bar: while the device is apart (D3129), never for
 *  a device that has not met another. */
export function showsNotConnected(state: OtherDevicesState): boolean {
  return state.apart
}

/** Keeps `connected` and `apart` from each welcome and the `connected` event, and the also-wrote notes from
 *  `offline_branch` and from `branches`, asked after each welcome so that the notes survive a reload (the owner,
 *  2026-12-20, Taiga #1063). */
export class OtherDevices {
  constructor(private state: OtherDevicesState) {}

  /** A welcome, the first or after connecting again. The notes stay, and the device's list adds any the window
   *  missed, as after a reload: a note is not made untrue by connecting again. */
  welcome(welcome: Welcome, socket: WindowSocket): void {
    this.state.connected = welcome.connected
    this.state.apart = welcome.apart
    socket.on('connected', ({ connected, apart }) => {
      this.state.connected = connected
      this.state.apart = apart
    })
    socket.on('offline_branch', ({ branch }) => this.otherBranch(branch, welcome))
    void this.listBranches(socket, welcome)
  }

  /** The branches the device lists, each a note unless it is the window's own; a refusal, as from a device of an
   *  older build, leaves the notes as they are. */
  private async listBranches(socket: WindowSocket, welcome: Welcome) {
    try {
      const branches = await socket.request('branches', {})
      for (const branch of branches) this.otherBranch(branch, welcome)
    } catch {
      // Nothing to note: the window shows what `offline_branch` told it.
    }
  }

  /** Notes someone else's branch, written while apart: an offline one, or main when they wrote on main, which then
   *  comes by its own id, never as the window's main (the owner, 2026-12-20). */
  private otherBranch(branch: Branch, { branch: ownBranch, user }: { branch: BranchId; user: User }) {
    // This window's own lines are not someone else's work; neither is a restore or a removal.
    if (branch.active || branch.id === ownBranch) return
    if (branch.kind !== 'offline' && branch.kind !== 'main') return
    // A note told again names its author once their presence has come (Taiga #1063).
    const noted = this.state.alsoWrote.find((note) => note.branch === branch.id)
    const who = { name: branch.label, own: branch.label === user, together: branch.together ?? false }
    if (noted) Object.assign(noted, who)
    else this.state.alsoWrote.push({ branch: branch.id, ...who })
  }
}
