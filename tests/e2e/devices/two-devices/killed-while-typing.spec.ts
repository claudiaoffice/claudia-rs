// Two-device scenarios, rule "When Ana's device is killed while she types, her words are there again after the
// restart, on both" (doc/specs/p2p-cut/two-devices.feature, Taiga #1065): two real devices, Ana's killed at once, as a
// crash kills it, and started again on the same ports and data folder.
import { POLL, SHOW_MS } from '../harness/composes-window.js'
import { FAR_AWAY, LOST_DEVICE_BAR, NOT_CONNECTED_BAR, WITHIN_5_SECONDS, WITHIN_A_SECOND, drawWithin, expect, test } from '../harness/two-devices.js'

const RED_FOX = 'The quick brown red fox jumps over the lazy dog'
/** "Half a second after the last letter she typed". */
const KILLED_AFTER_MS = 500

test("Ana's words typed before her device was killed appear on both devices after it is started again", async ({ two }) => {
  const { ana, anaWindow, benWindow } = two
  await anaWindow.caretAfter('brown')
  await anaWindow.type(' red')
  const lastLetter = Date.now()
  await drawWithin([benWindow], [RED_FOX, FAR_AWAY], SHOW_MS)
  expect(await benWindow.marksHeldAround('brown red', 'Held by Ana'), "Ben's window shows it as Ana's typing").toBe(true)
  await anaWindow.window.page.waitForTimeout(Math.max(KILLED_AFTER_MS - (Date.now() - lastLetter), 0))
  // Her window dials her device in vain until it is back, and its browser says so.
  anaWindow.window.expectedErrors.push(`${ana.url.replace('http', 'ws')}/api/docs/${anaWindow.doc}/ws`)
  await ana.kill()
  const killed = Date.now()

  await expect.poll(() => anaWindow.bar(), { message: "Ana's bar", timeout: SHOW_MS, intervals: POLL }).toBe(LOST_DEVICE_BAR)
  await anaWindow.type('x')
  expect(await anaWindow.paragraphs(), "Ana's window refuses typing").toEqual([RED_FOX, FAR_AWAY])
  const left = () => Math.max(WITHIN_5_SECONDS - (Date.now() - killed), 0)
  await expect.poll(() => benWindow.bar(), { message: "Ben's bar", timeout: left(), intervals: POLL }).toBe(NOT_CONNECTED_BAR)
  await expect.poll(() => benWindow.peerCarets(), { message: "Ben's window draws Ana's caret", timeout: left(), intervals: POLL }).toEqual([])
  await expect.poll(() => benWindow.marksHeld(), { message: "Ben's window marks Ana's words", timeout: left(), intervals: POLL }).toBe(false)

  await ana.start()
  const started = Date.now()
  await expect.poll(() => anaWindow.bar(), { message: "Ana's window connects again by itself", timeout: SHOW_MS, intervals: POLL }).toBe('')
  await drawWithin([anaWindow], [RED_FOX, FAR_AWAY], SHOW_MS)
  const leftOnceStarted = () => Math.max(WITHIN_5_SECONDS - (Date.now() - started), 0)
  await drawWithin([benWindow], [RED_FOX, FAR_AWAY], leftOnceStarted())
  // Her words come a moment before the release of her claim on them.
  await expect.poll(() => benWindow.marksHeld(), { message: "Ben's window marks held words", timeout: leftOnceStarted(), intervals: POLL }).toBe(false)

  await anaWindow.caretAfter('dog')
  await anaWindow.type('s')
  await drawWithin([anaWindow, benWindow], ['The quick brown red fox jumps over the lazy dogs', FAR_AWAY], WITHIN_A_SECOND)
})
