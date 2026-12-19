// What a window knows of the document's other devices (Taiga #1048): whether the device is connected to them, for the
// connection indicator (D3164); whether it is apart, for the "Not connected to other devices" bar (D3129); and the
// note that someone else also wrote while the devices were apart (the owner's Q7, 2026-12-18: protocol 4's
// `offline_branch` about the other's branch).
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
 *  `offline_branch`. */
export class OtherDevices {
  constructor(private state: OtherDevicesState) {}

  /** A welcome, the first or after connecting again. The notes stay: the device tells of a branch once, when the
   *  devices meet, and connecting the window again to its own device does not make it untrue. */
  welcome(welcome: Welcome, socket: WindowSocket): void {
    this.state.connected = welcome.connected
    this.state.apart = welcome.apart
    socket.on('connected', ({ connected, apart }) => {
      this.state.connected = connected
      this.state.apart = apart
    })
    socket.on('offline_branch', ({ branch }) => this.offlineBranch(branch))
  }

  private offlineBranch(branch: Branch) {
    // This window's own line is not someone else's work; neither is a restore or a removal.
    if (branch.kind !== 'offline' || branch.active) return
    if (this.state.alsoWrote.some((note) => note.branch === branch.id)) return
    this.state.alsoWrote.push({ branch: branch.id, name: branch.label })
  }
}
