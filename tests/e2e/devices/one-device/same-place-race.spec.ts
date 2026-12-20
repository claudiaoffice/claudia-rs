// One-device scenario, rule "When both windows type at the same place at the same moment, the device keeps one"
// (doc/specs/p2p-cut/one-device.feature, @extended, Taiga #1057): a real device, two composes windows of the web build
// on one document, a letter pressed in each right after the other. Whichever reaches the device first, the outcome is
// the one the scenario allows.
import { expect, test } from '../harness/fixtures.js'
import { POLL, SHOW_MS, TYPING_ELSEWHERE, openTwoWindows, startScenarioDevice, textReads } from '../harness/composes-window.js'

test('The letter that reaches the device first stays, the other vanishes with the note', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const [first, second] = await openTwoWindows(ana, openWindow)
  await first.write('Hello world')
  await textReads(ana, [first, second], ['Hello world'])
  await first.caretAfter('Hello')
  await second.caretAfter('Hello')
  await first.type('a')
  await second.type('b')
  await expect
    .poll(async () => [await first.note(), await second.note()], { message: 'the window whose letter vanished says why', timeout: SHOW_MS, intervals: POLL })
    .toContain(TYPING_ELSEWHERE)
  const notes = [await first.note(), await second.note()]
  const kept = notes[0] === TYPING_ELSEWHERE ? 'b' : 'a'
  expect(notes).toEqual(kept === 'b' ? [TYPING_ELSEWHERE, ''] : ['', TYPING_ELSEWHERE])
  await textReads(ana, [first, second], [`Hello${kept} world`])
})
