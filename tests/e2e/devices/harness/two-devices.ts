// Ana and Ben on two devices (doc/specs/p2p-cut/two-devices.feature, Taiga #1065): the background of every scenario,
// as the fixture `two` sets it up, and what the scenarios read of both at once.
//
// Ana creates the document "cut" on her device and writes the two paragraphs; She invites Ben, and his device has it too
// because her device's file is copied to his while both are stopped, as a person copies a claudia file. Then he sends it to her, through
// the relay of `network.ts`, so that a test can break the network between them and bring it back.
import { expect, test as base } from './fixtures.js'
import type { HarnessDevice } from './devices.js'
import { Network } from './network.js'
import { allAreUsers, comeIn, inviteTo } from './inviting.js'
import { ComposesWindow, IDLE_PASSED_MS, POLL, SHOW_MS, keptParagraphs, makeScenarioDevice } from './composes-window.js'

/** The background's two paragraphs. */
export const FOX = 'The quick brown fox jumps over the lazy dog'
export const FAR_AWAY = 'Far away'
/** "Within a second", as the scenarios measure what one window shows of the other's typing and caret. */
export const WITHIN_A_SECOND = 1_000
/** "Within 5 seconds", as the scenarios measure what the windows show once the network breaks or is back. */
export const WITHIN_5_SECONDS = 5_000
/** What every window says while its device is apart (D3129), as its bar begins and its indicator says it. */
export const NOT_CONNECTED = 'Not connected to other devices'
export const NOT_CONNECTED_BAR = 'Not connected to other devices: what you write is kept and shared when they are back'
/** The bar while a window has lost its own device and connects again by itself (skeleton §2.7). */
export const LOST_DEVICE_BAR = 'The connection to your device was lost. Connecting again… you can type again once it is back.'
/** What the indicator says while the device is connected to another (D3164). */
export const CONNECTED = 'Connected to other devices'

/** Ana's and Ben's devices, the network between them, and each one's window on the document "cut". */
export interface TwoDevices {
  ana: HarnessDevice
  ben: HarnessDevice
  network: Network
  anaWindow: ComposesWindow
  benWindow: ComposesWindow
}

export const test = base.extend<{ two: TwoDevices }>({
  two: async ({ devices, openWindow }, use) => {
    const ana = makeScenarioDevice(devices)
    await ana.start()
    const first = await ComposesWindow.create(await openWindow(ana), 'cut', "Ana's window")
    await first.write(FOX, FAR_AWAY)
    await expect.poll(() => keptParagraphs(ana, first.doc), { message: 'her device keeps', timeout: IDLE_PASSED_MS, intervals: POLL }).toEqual([FOX, FAR_AWAY])
    await first.close()
    const ben = makeScenarioDevice(devices)
    ben.isNotReached()
    const code = await inviteTo(ana, first.doc, ben.author)
    const network = new Network(ana.peerAddress ?? '')
    try {
      // While her device still runs: once it has stopped, the free port the relay is given could be one her device asks for again.
      await network.up()
      expect(await ana.stop()).toBe(0)
      ben.copyDocumentFrom(ana, first.doc)
      await ana.start()
      await ben.start()
      await ben.connectTo(ana, first.doc, network.address)
      // Both say so once the connection has met (D3161); the windows' indicator says it once the device tells them.
      const met = new RegExp(`connected to another device document=${first.doc}\\b`)
      await Promise.all([ana.says(met), ben.says(met)])
      await comeIn(ben, first.doc, code)
      await allAreUsers([ana, ben], first.doc)
      const anaWindow = await ComposesWindow.open(await openWindow(ana), first.doc, "Ana's window")
      const benWindow = await ComposesWindow.open(await openWindow(ben), first.doc, "Ben's window")
      for (const window of [anaWindow, benWindow]) {
        await expect.poll(() => window.paragraphs(), { message: `${window.name} draws`, timeout: SHOW_MS, intervals: POLL }).toEqual([FOX, FAR_AWAY])
      }
      await use({ ana, ben, network, anaWindow, benWindow })
    } finally {
      await network.down()
    }
  },
})

/** Every one of `windows` draws `paragraphs` within `within` ms of now. */
export async function drawWithin(windows: ComposesWindow[], paragraphs: string[], within: number): Promise<void> {
  const until = Date.now() + within
  for (const window of windows) {
    await expect
      .poll(() => window.paragraphs(), { message: `${window.name} draws`, timeout: Math.max(until - Date.now(), 0), intervals: POLL })
      .toEqual(paragraphs)
  }
}

/** Both devices keep `paragraphs` on main for `doc`: once every lock session has ended, after the idle time. */
export async function bothKeep(two: TwoDevices, paragraphs: string[]): Promise<void> {
  for (const device of [two.ana, two.ben]) {
    await expect
      .poll(() => keptParagraphs(device, two.anaWindow.doc), { message: `${device.author}'s device keeps`, timeout: IDLE_PASSED_MS, intervals: POLL })
      .toEqual(paragraphs)
  }
}

/** The network between the devices breaks, and both windows show that they are not connected to other devices. */
export async function breakNetwork(two: TwoDevices): Promise<void> {
  await two.network.break()
  for (const window of [two.anaWindow, two.benWindow]) {
    await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: WITHIN_5_SECONDS, intervals: POLL }).toBe(NOT_CONNECTED_BAR)
  }
}

/** Ana's caret is after "lazy" and Ben's after "Far", and each window draws the other's caret there, with the other's
 *  name. A window tells its place once its caret moves: one just opened, with its caret at the end, is seen nowhere
 *  yet. */
export async function seeEachOther({ anaWindow, benWindow }: TwoDevices): Promise<void> {
  await anaWindow.caretAfter('lazy')
  await benWindow.caretAfter('Far')
  await expect.poll(() => benWindow.showsCaretAfter('Ana', 'lazy'), { message: "Ben's window draws Ana's caret", timeout: SHOW_MS, intervals: POLL }).toBe(true)
  await expect.poll(() => anaWindow.showsCaretAfter('Ben', 'Far'), { message: "Ana's window draws Ben's caret", timeout: SHOW_MS, intervals: POLL }).toBe(true)
}

/** The note that `name` also wrote while the devices were apart. */
export const alsoWroteApart = (name: string) =>
  `${name} also wrote while you were apart, merging their work from their branch into yours becomes possible later`

export { expect }
