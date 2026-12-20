// Two-device scenarios, rule "When the connection breaks, both are told and write on; once it is back, what only one
// wrote arrives for both" (doc/specs/p2p-cut/two-devices.feature, Taiga #1065): two real devices, the network between
// them broken and brought back by the harness's relay, as a cable pulled out and put in again.
import { POLL } from '../harness/composes-window.js'
import {
  FAR_AWAY,
  FOX,
  NOT_CONNECTED,
  NOT_CONNECTED_BAR,
  WITHIN_5_SECONDS,
  WITHIN_A_SECOND,
  type TwoDevices,
  bothKeep,
  breakNetwork,
  drawWithin,
  expect,
  seeEachOther,
  test,
} from '../harness/two-devices.js'

// Waits for presence between devices (Taiga #1061) and a device apart (#1063): once it is on main, this is `test`.
test.fixme('When the connection breaks, each window says so within 5 seconds', async ({ two }) => {
  const { anaWindow, benWindow } = two
  await seeEachOther(two)
  await two.network.break()
  const broke = Date.now()
  const left = () => Math.max(WITHIN_5_SECONDS - (Date.now() - broke), 0)
  for (const window of [anaWindow, benWindow]) {
    await expect.poll(() => window.peerCarets(), { message: `${window.name} draws the other's caret`, timeout: left(), intervals: POLL }).toEqual([])
    await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: left(), intervals: POLL }).toBe(NOT_CONNECTED_BAR)
    await expect.poll(() => window.indicator(), { message: `${window.name}'s indicator`, timeout: left(), intervals: POLL }).toBe(NOT_CONNECTED)
  }
})

// Waits for presence between devices (Taiga #1061) and offline and back (#1063): once it is on main, this is `test`.
test.fixme('When only Ben wrote while apart, his words arrive once the connection is back', async ({ two }) => {
  const { anaWindow, benWindow } = two
  await seeEachOther(two)
  await breakNetwork(two)
  await benWindow.caretAfter('away')
  await benWindow.type('!')
  await benWindow.settle()
  await two.network.back()
  await isBackWithin5Seconds(two)
  const typed = [FOX, `${FAR_AWAY}!`]
  await drawWithin([anaWindow, benWindow], typed, WITHIN_5_SECONDS)
  await bothKeep(two, typed)
  for (const window of [anaWindow, benWindow]) expect(await window.alsoWrote(), `${window.name}'s notes`).toEqual([])
})

/** Within 5 seconds of now, neither window says it is not connected to other devices, and each draws the other's
 *  caret again, with their name. */
async function isBackWithin5Seconds({ anaWindow, benWindow }: TwoDevices): Promise<void> {
  const back = Date.now()
  const left = () => Math.max(WITHIN_5_SECONDS - (Date.now() - back), WITHIN_A_SECOND / 10)
  for (const [window, other] of [[anaWindow, 'Ben'], [benWindow, 'Ana']] as const) {
    await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: left(), intervals: POLL }).toBe('')
    await expect.poll(() => window.indicator(), { message: `${window.name}'s indicator`, timeout: left(), intervals: POLL }).not.toBe(NOT_CONNECTED)
    await expect
      .poll(async () => (await window.peerCarets()).map((caret) => caret.name), { message: `${window.name} draws ${other}'s caret`, timeout: left(), intervals: POLL })
      .toEqual([other])
  }
}
