// One-device scenarios, rule "The lock never reaches beyond the caret's paragraph"
// (doc/specs/p2p-cut/one-device.feature, Taiga #1057): a real device, two composes windows of the web build on one
// document, keys pressed one by one.
import { expect, test as base } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { POLL, SHOW_MS, type ComposesWindow, openTwoWindows, startScenarioDevice, textReads } from '../harness/composes-window.js'

/** Ana's device, and her first and second window with "Hello" and "world" written in two paragraphs in the first, and
 *  her second window's caret at the start of "world". */
const test = base.extend<{ ana: HarnessDevice; two: [ComposesWindow, ComposesWindow] }>({
  ana: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  two: async ({ ana, openWindow }, use) => {
    const [first, second] = await openTwoWindows(ana, openWindow)
    await first.write('Hello', 'world')
    await textReads(ana, [first, second], ['Hello', 'world'])
    await second.caretAtStartOf('world')
    await use([first, second])
  },
})

/** Ana has just typed " there" after "Hello" in her first window, and her second window marks the words she holds
 *  there, so that the idle time has not passed yet. */
async function typeThere(first: ComposesWindow, second: ComposesWindow): Promise<void> {
  await first.caretAfter('Hello')
  await first.type(' there')
  await first.settle()
  await expect.poll(() => second.marksHeldAround('Hello there'), { message: 'her second window marks', timeout: SHOW_MS, intervals: POLL }).toBe(true)
}

test('The end of one paragraph and the start of the next can be typed in at once', async ({ ana, two: [first, second] }) => {
  await typeThere(first, second)
  await second.type('big ')
  await textReads(ana, [first, second], ['Hello there', 'big world'])
})

test('Backspace at the start of a paragraph joins it to one whose end is held in the other window', async ({ ana, two: [first, second] }) => {
  await typeThere(first, second)
  await second.press('Backspace')
  await textReads(ana, [first, second], ['Hello thereworld'])
})
