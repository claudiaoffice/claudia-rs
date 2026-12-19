// What a window knows of the document's other devices (Taiga #1048): whether the device is connected to them, for the
// "Not connected to other devices" bar and the connection indicator (D3164), and the note that someone else also wrote
// while the devices were apart (the owner's Q7, 2026-12-18: protocol 4's `offline_branch` about the other's branch).
import type { Branch, BranchId, Welcome } from '../protocol-4.generated'
import type { WindowSocket } from './window-socket'

/** Someone else's branch, written while apart, that main does not have (#1099): the note names them by its label. */
export interface AlsoWrote {
  branch: BranchId
  /** Their name, from their presence, or the device's words for "another device" when none was known. */
  name: string
}

/** The part of a window's state this module keeps. */
export interface OtherDevicesState {
  /** Whether one of the document's connections to other devices has caught up (D3164); `null` until the device says. */
  connected: boolean | null
  /** The branches others wrote while apart, newest last; each one's note stays while the window is open. */
  alsoWrote: AlsoWrote[]
}

export function emptyOtherDevices(): OtherDevicesState {
  return { connected: null, alsoWrote: [] }
}

/** Whether the window shows the "Not connected to other devices" bar: only once the device said so. */
export function showsNotConnected(state: OtherDevicesState): boolean {
  return state.connected === false
}

export class OtherDevices {
  constructor(private state: OtherDevicesState) {}

  /** A welcome, the first or after connecting again. The notes stay: the device tells of a branch once, when the
   *  devices meet, and connecting the window again to its own device does not make it untrue. */
  welcome(_welcome: Welcome, socket: WindowSocket): void {
    socket.on('offline_branch', ({ branch }) => this.offlineBranch(branch))
  }

  private offlineBranch(branch: Branch) {
    // This window's own line is not someone else's work; neither is a restore or a removal.
    if (branch.kind !== 'offline' || branch.active) return
    if (this.state.alsoWrote.some((note) => note.branch === branch.id)) return
    this.state.alsoWrote.push({ branch: branch.id, name: branch.label })
  }
}
