// One-device scenarios, rule "What Ana types is kept as she types it" (doc/specs/p2p-cut/one-device.feature, Taiga
// #1057): a real device and the composes window of the web build, keys pressed one by one.
import { expect, test } from '../harness/fixtures.js'
import { ComposesWindow, keptParagraphs, startScenarioDevice, textReads } from '../harness/composes-window.js'

test('What Ana types is in the text when she opens the document again', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await ComposesWindow.create(await openWindow(ana), 'cut')
  await window.type('Hello world')
  await window.settle()
  await window.close()
  const again = await ComposesWindow.open(await openWindow(ana), window.doc)
  await textReads(ana, [again], ['Hello world'])
})

test('What Ana types is in the text after her device is stopped and started again', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await ComposesWindow.create(await openWindow(ana), 'cut')
  await window.type('Hello world')
  await window.settle()
  await window.close()
  expect(await ana.stop()).toBe(0)
  await ana.start()
  const again = await ComposesWindow.open(await openWindow(ana), window.doc)
  await textReads(ana, [again], ['Hello world'])
})

test('Letters typed and deleted again leave only what stays', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await ComposesWindow.create(await openWindow(ana), 'cut')
  await window.type('teh')
  await window.press('Backspace', 2)
  await window.type('he')
  await textReads(ana, [window], ['the'])
})

test('A pause longer than the idle time changes nothing for Ana', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await ComposesWindow.create(await openWindow(ana), 'cut')
  await window.type('Hello')
  // The idle time has passed once the device has made the session's step.
  await textReads(ana, [window], ['Hello'])
  await window.type(' world')
  await textReads(ana, [window], ['Hello world'])
  expect(await window.marksHeld()).toBe(false)
  expect(await keptParagraphs(ana, window.doc)).toEqual(['Hello world'])
})
