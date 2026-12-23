// One-device scenarios, rule "Enter makes a paragraph, Backspace and Delete join two"
// (doc/specs/p2p-cut/one-device.feature, Taiga #1057): a real device and the composes window of the web build, keys
// pressed one by one.
import { expect, test as base } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, startScenarioDevice, textReads } from '../harness/composes-window.js'

/** Ana's device with the scenarios' lock settings, and her window on a new composes document "cut". */
const test = base.extend<{ ana: HarnessDevice; window: ComposesWindow }>({
  ana: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  window: async ({ ana, openWindow }, use) => {
    await use(await ComposesWindow.create(await openWindow(ana), 'cut'))
  },
})

test('Enter in the middle of a paragraph splits it', async ({ ana, window }) => {
  await window.write('Hello world')
  await window.caretAfter('Hello')
  await window.press('Enter')
  await textReads(ana, [window], ['Hello', ' world'])
  expect(await window.caret()).toEqual([1, 0])
})

test('Enter at the start of a paragraph puts an empty paragraph above it', async ({ ana, window }) => {
  await window.write('Hello')
  await window.caretAtStartOf('Hello')
  await window.press('Enter')
  await textReads(ana, [window], ['', 'Hello'])
  expect(await window.caret()).toEqual([1, 0])
})

test('Backspace at the start of a paragraph joins it to the one above', async ({ ana, window }) => {
  await window.write('Hello', 'world')
  await window.caretAtStartOf('world')
  await window.press('Backspace')
  await textReads(ana, [window], ['Helloworld'])
  expect(await window.caret()).toEqual([0, 'Hello'.length])
})

test('Backspace at the start of the first paragraph does nothing', async ({ ana, window }) => {
  await window.write('Hello', 'world')
  await window.caretAtStartOf('Hello')
  await window.press('Backspace')
  await textReads(ana, [window], ['Hello', 'world'])
  expect(await window.caret()).toEqual([0, 0])
})

test('Delete at the end of a paragraph joins the next one to it', async ({ ana, window }) => {
  await window.write('Hello', 'world')
  await window.caretAfter('Hello')
  await window.press('Delete')
  await textReads(ana, [window], ['Helloworld'])
})

test('Typing over a selection across two paragraphs replaces it', async ({ ana, window }) => {
  await window.write('One two', 'three four')
  await window.select('two', 'three')
  await window.type('and')
  await textReads(ana, [window], ['One and four'])
})

test('Typing over words at the end of the text keeps every letter', async ({ ana, window }) => {
  await window.write('Two words')
  await window.select('words', 'words')
  await window.type('men')
  await textReads(ana, [window], ['Two men'])
})
