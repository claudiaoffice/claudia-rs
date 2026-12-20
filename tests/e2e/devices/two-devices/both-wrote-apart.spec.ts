// Two-device scenarios, rule "When both wrote while apart, each goes on with their own work, and is told of the
// other's" (doc/specs/p2p-cut/two-devices.feature, Taiga #1065, #1099): two real devices, the network between them
// broken and brought back by the harness's relay.
import { POLL } from '../harness/composes-window.js'
import { FAR_AWAY, FOX, WITHIN_5_SECONDS, WITHIN_A_SECOND, alsoWroteBy, breakNetwork, drawWithin, expect, test } from '../harness/two-devices.js'

const RED_FOX = 'The quick brown red fox jumps over the lazy dog'

// Waits for offline and back (Taiga #1063): once it is on main, this is `test`.
test.fixme('Both write while apart, and once the connection is back each keeps their own text and is told', async ({ two }) => {
  const { anaWindow, benWindow } = two
  await breakNetwork(two)
  await anaWindow.caretAfter('brown')
  await benWindow.caretAfter('away')
  await Promise.all([anaWindow.type(' red'), benWindow.type('!')])
  await Promise.all([anaWindow.settle(), benWindow.settle()])
  await two.network.back()
  const back = Date.now()
  for (const window of [anaWindow, benWindow]) {
    await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: WITHIN_5_SECONDS - (Date.now() - back), intervals: POLL }).toBe('')
  }
  await drawWithin([anaWindow], [RED_FOX, FAR_AWAY], 0)
  await drawWithin([benWindow], [FOX, `${FAR_AWAY}!`], 0)
  await expect.poll(() => anaWindow.alsoWrote(), { message: "Ana's notes", timeout: WITHIN_5_SECONDS, intervals: POLL }).toEqual([alsoWroteBy('Ben')])
  await expect.poll(() => benWindow.alsoWrote(), { message: "Ben's notes", timeout: WITHIN_5_SECONDS, intervals: POLL }).toEqual([alsoWroteBy('Ana')])
  for (const window of [anaWindow, benWindow]) expect(await window.peerCarets(), `${window.name} draws the other's caret`).toEqual([])

  await anaWindow.caretAfter('dog')
  await anaWindow.type('s')
  await anaWindow.settle()
  // What does not come is seen only by waiting: as long as a letter of one takes to reach the other's window.
  await benWindow.window.page.waitForTimeout(WITHIN_A_SECOND)
  expect(await benWindow.paragraphs(), "Ben's window draws").toEqual([FOX, `${FAR_AWAY}!`])
  expect(await benWindow.marksHeld(), "Ben's window marks held words").toBe(false)
})
