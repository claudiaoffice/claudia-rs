// E18.13, rule "A copy made while someone is typing works like any other" (doc/specs/e18-13/one-file.feature), and what
// both are told when their devices connect.
import { expect, test } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, makeScenarioDevice, startScenarioDevice } from '../harness/composes-window.js'
import { comeIn, inviteTo } from '../harness/inviting.js'

const FOX = 'The quick brown fox jumps over the lazy dog'
/** How long a file put into the folder may take to be a document there. */
const FOLLOWED_MS = 15_000
/** Ana's typing goes on for longer than the test takes: her words stay held. */
const STILL_TYPING = 'format = 1\n[locks]\nidle = 300\nlongest = 300\nradius = 3\n'

/** Whether `device` lists the document `doc`. */
async function has(device: HarnessDevice, doc: string): Promise<boolean> {
  const list = (await (await fetch(`${device.url}/api/docs`)).json()) as { documents: { id: string }[] }
  return list.documents.some(({ id }) => id === doc)
}

test('[must not break: E18.13] Ben edits the words Ana was typing in when he copied the file', async ({ devices, openWindow }) => {
  const ana = makeScenarioDevice(devices)
  await ana.start()
  const first = await ComposesWindow.create(await openWindow(ana), 'Thesis', "Ana's window")
  await first.write(FOX)
  await expect.poll(() => keptParagraphs(ana, first.doc), { timeout: IDLE_PASSED_MS }).toEqual([FOX])
  await first.close()
  const code = await inviteTo(ana, first.doc, 'Ben')
  expect(await ana.stop()).toBe(0)
  ana.writeSettings(STILL_TYPING)
  await ana.start()
  const anas = await ComposesWindow.open(await openWindow(ana), first.doc, "Ana's window")
  await anas.caretAfter('brown')
  await anas.type(' unfinished')
  await anas.settle()

  const ben = await startScenarioDevice(devices)
  ben.copyDocumentFrom(ana, first.doc)
  await expect.poll(() => has(ben, first.doc), { timeout: FOLLOWED_MS }).toBe(true)
  await comeIn(ben, first.doc, code)
  const bens = await ComposesWindow.open(await openWindow(ben), first.doc, "Ben's window")
  expect(await bens.paragraphs(), 'the words Ana had not finished are not in his copy').toEqual([FOX])
  // In its first second his device still waits for another, and Ana's words are held (doc/implementation-notes/e18-13-copy-while-typing.md).
  await expect.poll(() => bens.bar(), { message: 'Ben is told that he is not connected', timeout: SHOW_MS }).toContain('Not connected')
  await bens.caretAfter('brown')
  await bens.type(' red')
  await bens.settle()
  const written = FOX.replace('brown', 'brown red')
  await expect.poll(() => bens.paragraphs(), { timeout: SHOW_MS }).toEqual([written])
  await bens.reopen()
  await expect.poll(() => bens.paragraphs(), { message: 'after he opens it again', timeout: SHOW_MS }).toEqual([written])
  await bens.close()
  expect(await ben.stop()).toBe(0)

  // Their devices connect: both have written, so nothing is mixed and each is told.
  await anas.close()
  await expect.poll(() => keptParagraphs(ana, first.doc), { timeout: SHOW_MS }).toEqual([FOX.replace('brown', 'brown unfinished')])
  await ben.start()
  await ben.connectTo(ana, first.doc)
  const windows = [
    await ComposesWindow.open(await openWindow(ana), first.doc, "Ana's window"),
    await ComposesWindow.open(await openWindow(ben), first.doc, "Ben's window"),
  ] as const
  for (const window of windows) {
    await expect.poll(() => window.alsoWrote(), { message: `${window.name} says so`, timeout: SHOW_MS }).toHaveLength(1)
  }
  expect(await windows[0].paragraphs()).toEqual([FOX.replace('brown', 'brown unfinished')])
  expect(await windows[1].paragraphs()).toEqual([written])
})
