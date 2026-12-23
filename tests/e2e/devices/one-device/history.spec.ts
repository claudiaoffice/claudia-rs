// E18.2, rule "What Ana types appears on the page at once, and in the history after a short pause"
// (doc/specs/e18-2/typing-with-history.feature): a real device and the web build, History & Chat read as a person does.
import { expect, test as base } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, openTwoWindows, POLL, startScenarioDevice, textReads } from '../harness/composes-window.js'

const test = base.extend<{ device: HarnessDevice; ana: ComposesWindow }>({
  device: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  ana: async ({ device, openWindow }, use) => {
    await use(await ComposesWindow.create(await openWindow(device), 'Thesis'))
  },
})

/** The history of `window` comes to say that `done` was done, after the document was created. */
async function historySays(window: ComposesWindow, done: string[]): Promise<void> {
  await expect.poll(() => window.done(), { message: `${window.name}'s history`, timeout: IDLE_PASSED_MS, intervals: POLL }).toEqual(done)
}

test('[must not break: E18.2] Typing gives one line in the history, and going on after a pause a second', async ({ device, ana }) => {
  await ana.type('Hello')
  await historySays(ana, ['typed “Hello”'])
  const [, line] = await ana.history()
  expect(line?.who).toBe(device.author)
  expect(line?.time).toMatch(/\d{1,2}:\d{2}/)
  await ana.type(' world')
  await historySays(ana, ['typed “Hello”', 'typed “ world”'])
  await textReads(device, [ana], ['Hello world'])
})

test('Enter gives a line of its own', async ({ device, ana }) => {
  await ana.write('One', 'Two')
  await historySays(ana, ['typed “One”', 'new paragraph', 'typed “Two”'])
  await textReads(device, [ana], ['One', 'Two'])
})

test('Letters typed and deleted again before a pause leave no trace in the history', async ({ ana }) => {
  await ana.type('teh')
  await ana.press('Backspace', 2)
  await ana.type('he')
  await historySays(ana, ['typed “the”'])
})

test('Deleting words says which', async ({ device, ana }) => {
  await ana.type('Hello world')
  await historySays(ana, ['typed “Hello world”'])
  await ana.select(' world', ' world')
  await ana.press('Delete')
  await historySays(ana, ['typed “Hello world”', 'deleted “ world”'])
  await textReads(device, [ana], ['Hello'])
})

test('The history shows the same lines after claudia was restarted', async ({ device, ana, openWindow }) => {
  await ana.type('Hello world')
  await historySays(ana, ['typed “Hello world”'])
  const before = await ana.history()
  await ana.close()
  expect(await device.stop()).toBe(0)
  await device.start()
  const again = await ComposesWindow.open(await openWindow(device), ana.doc)
  await expect.poll(() => again.history(), { timeout: IDLE_PASSED_MS, intervals: POLL }).toEqual(before)
})

test("Ana's second window shows the same history", async ({ device, openWindow }) => {
  const [first, second] = await openTwoWindows(device, openWindow)
  await first.type('Hello')
  await historySays(first, ['typed “Hello”'])
  await historySays(second, ['typed “Hello”'])
  expect(await second.history()).toEqual(await first.history())
})

test('Older lines are reached with the wheel, and nothing not built yet gets in the way', async ({ ana }) => {
  for (let k = 0; k < 40; k++) await ana.press('Enter')
  await expect.poll(async () => (await ana.done()).length, { timeout: IDLE_PASSED_MS, intervals: POLL }).toBe(40)
  const { page } = ana.window
  const list = page.getByRole('list', { name: 'everything that was done to this document' })
  const scrolled = () => list.evaluate((el) => el.scrollTop)
  await expect.poll(scrolled).toBeGreaterThan(0)
  const bottom = await scrolled()
  await list.hover()
  await page.mouse.wheel(0, -200)
  await expect.poll(scrolled).toBeLessThan(bottom)
  await list.getByText('new paragraph').last().click({ button: 'right' })
  // The Help tab, which is not shown, says the first sentence too.
  await expect(page.getByText('This is not in this build yet.').filter({ visible: true })).toHaveCount(0)
  await expect(page.getByText(/^Redact/).filter({ visible: true })).toHaveCount(0)
})
