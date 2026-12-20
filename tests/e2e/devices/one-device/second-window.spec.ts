// One-device scenarios, rule "Ana's second window shows the words she holds in the first, and keeps out of them"
// (doc/specs/p2p-cut/one-device.feature, Taiga #1057): a real device, two composes windows of the web build on one
// document, keys pressed one by one.
//
// A caret a scenario puts inside the held words of the other window is put there before those words are held: the
// window draws its own caret inside a preview at the preview's start, so the arrow keys cannot find the place there.
import { expect, test as base } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import {
  IDLE_PASSED_MS,
  IDLE_SECONDS,
  LONGEST_SECONDS,
  POLL,
  SHOW_MS,
  TYPING_ELSEWHERE,
  type ComposesWindow,
  openTwoWindows,
  startScenarioDevice,
  textReads,
} from '../harness/composes-window.js'

const FOX = 'The quick brown fox jumps over the lazy dog'
const RED_FOX = 'The quick brown red fox jumps over the lazy dog'
const QUICKX = 'The quickx brown red fox jumps over the lazy dog'
/** How long the note next to the caret may stay: "a few seconds". */
const NOTE_MS = 10_000
/** How soon after the typing window closes its lock is gone "at once": well within the half of the idle time left. */
const AT_ONCE_MS = IDLE_SECONDS * 350

/** Ana's device, and her first and second window with the fox sentence written in the first and kept by the device. */
const test = base.extend<{ ana: HarnessDevice; two: [ComposesWindow, ComposesWindow] }>({
  ana: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  two: async ({ ana, openWindow }, use) => {
    const [first, second] = await openTwoWindows(ana, openWindow)
    await first.write(FOX)
    await textReads(ana, [first, second], [FOX])
    await use([first, second])
  },
})

/** Ana has just typed " red" after "brown" in her first window: the device has every letter, and her second window
 *  marks the words she holds. A letter is sent once the one before it is answered (D3120), so a test that typed in the
 *  other window before then would race the letters still on their way, as the extended rule's scenario does. */
async function typeRed(first: ComposesWindow, second: ComposesWindow): Promise<void> {
  await first.caretAfter('brown')
  await first.type(' red')
  await first.settle()
  await expect.poll(() => second.marksHeld(), { message: 'her second window marks held words', timeout: SHOW_MS, intervals: POLL }).toBe(true)
}

test('The second window marks the words Ana holds in the first, and shows them as she types', async ({ two: [first, second] }) => {
  await first.caretAfter('brown')
  await first.type(' red')
  // Shown while the words are still held, so before the idle time has passed: the marks go when the session ends.
  await expect
    .poll(async () => [await second.paragraphs(), await second.marksHeldAround('brown red')], {
      message: 'her second window shows the held words as she types',
      timeout: SHOW_MS,
      intervals: POLL,
    })
    .toEqual([[RED_FOX], true])
  expect(await first.marksHeld()).toBe(false)
})

test('A letter typed inside the words held in the other window never appears, and the window says why', async ({ ana, two: [first, second] }) => {
  await second.caretAfter('quick')
  await typeRed(first, second)
  await second.type('x')
  await expect.poll(() => second.note(), { message: "her second window's note", timeout: SHOW_MS, intervals: POLL }).toBe(TYPING_ELSEWHERE)
  expect(await second.paragraphs()).toEqual([RED_FOX])
  expect(await first.paragraphs()).toEqual([RED_FOX])
  await expect.poll(() => second.note(), { message: 'the note goes after a few seconds', timeout: NOTE_MS, intervals: POLL }).toBe('')
  await textReads(ana, [first, second], [RED_FOX])
})

test('After a pause longer than the idle time, the second window may type there', async ({ ana, two: [first, second] }) => {
  await second.caretAfter('quick')
  await typeRed(first, second)
  await expect.poll(() => second.marksHeld(), { message: 'her second window shows no mark', timeout: IDLE_PASSED_MS, intervals: POLL }).toBe(false)
  await second.type('x')
  await textReads(ana, [first, second], [QUICKX])
})

test('Typing outside the held words in the second window takes the lock over', async ({ ana, two: [first, second] }) => {
  await first.press('Enter')
  await first.type('Far away')
  await textReads(ana, [first, second], [FOX, 'Far away'])
  await second.caretAfter('away')
  await typeRed(first, second)
  await second.type('!')
  await expect
    .poll(async () => [await second.paragraphs(), await first.marksHeldAround('away!'), await second.marksHeld()], {
      message: 'the lock went over to her second window',
      timeout: SHOW_MS,
      intervals: POLL,
    })
    .toEqual([[RED_FOX, 'Far away!'], true, false])
  await textReads(ana, [first, second], [RED_FOX, 'Far away!'])
})

test('The lock moves with the caret', async ({ two: [first, second] }) => {
  await typeRed(first, second)
  await first.caretAfter('dog')
  await first.type('s')
  await expect
    .poll(async () => [await second.marksHeldAround('dogs'), (await second.held()).some(({ text }) => text.includes('brown'))], {
      message: 'the lock moved to the end of the text',
      timeout: SHOW_MS,
      intervals: POLL,
    })
    .toEqual([true, false])
})

test('Typing on past the longest time hands the lock over without a gap', async ({ ana, two: [first, second] }) => {
  test.slow()
  await second.caretAfter('lazy')
  await first.caretAfter('dog')
  const letters = 'abcdefghijklmnopqrstuvwyz'
  let typed = ''
  const began = Date.now()
  while (Date.now() - began < (LONGEST_SECONDS + IDLE_SECONDS) * 1000) {
    const letter = letters[typed.length % letters.length] ?? 'a'
    await first.type(letter)
    typed += letter
    if (typed.length === 1) {
      await expect.poll(() => second.marksHeld(), { message: 'her second window marks held words', timeout: SHOW_MS, intervals: POLL }).toBe(true)
    }
    const seconds = ((Date.now() - began) / 1000).toFixed(1)
    expect(await second.marksHeld(), `her second window marked no held words after ${seconds} s`).toBe(true)
    await second.type('x')
    await first.window.page.waitForTimeout(100) // a person's pace
  }
  await first.settle()
  await textReads(ana, [first, second], [FOX + typed])
})

test('Closing the window Ana types in keeps her text and ends the lock at once', async ({ ana, two: [first, second] }) => {
  await second.caretAfter('quick')
  await typeRed(first, second)
  // Closed half the idle time after her last letter, so that a lock ended by the idle time would go only about that
  // long after the close, and one ended by the close goes well before.
  await first.window.page.waitForTimeout(IDLE_SECONDS * 500)
  await first.close()
  const closed = Date.now()
  await expect
    .poll(async () => [await second.paragraphs(), await second.marksHeld()], {
      message: 'her second window shows her text without a mark',
      timeout: SHOW_MS,
      intervals: POLL,
    })
    .toEqual([[RED_FOX], false])
  expect(Date.now() - closed, 'the lock ended at once, not after the idle time').toBeLessThan(AT_ONCE_MS)
  await second.type('x')
  await textReads(ana, [second], [QUICKX])
})

test('Reloading the window Ana types in keeps her text', async ({ ana, two: [first, second] }) => {
  await typeRed(first, second)
  await first.reopen()
  await textReads(ana, [first, second], [RED_FOX])
})
