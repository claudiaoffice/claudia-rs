// E18.2 (doc/specs/e18-2/typing-with-history.feature): the composes window as it is designed, on a real device.
import { expect, test as base } from '../harness/fixtures.js'
import { ComposesWindow, startScenarioDevice, textReads } from '../harness/composes-window.js'
import type { HarnessDevice } from '../harness/devices.js'

const NOT_BUILT = 'This is not in this build yet.'

const test = base.extend<{ device: HarnessDevice; thesis: ComposesWindow }>({
  device: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  thesis: async ({ device, openWindow }, use) => {
    await use(await ComposesWindow.create(await openWindow(device), 'Thesis'))
  },
})

test('[must not break: E18.2] Ana creates a text and lands in the composes window', async ({ thesis }) => {
  const { page } = thesis.window
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Thesis')
  await expect(page.getByRole('menubar')).toBeVisible()
  await expect(page.locator('[data-region=toolbar]')).toBeVisible()
  await expect(page.getByText('History & Chat')).toBeVisible()
  await expect(page.getByTestId('text')).toBeFocused()
  expect(await thesis.paragraphs()).toEqual([''])
  expect(await thesis.caret()).toEqual([0, 0])
  await expect(page.getByText(NOT_BUILT)).toHaveCount(0) // nothing says so before she asks for something
})

test('[must not break: E18.2] What Ana types appears on the page at once, and is kept', async ({ device, thesis }) => {
  await thesis.type('One')
  await thesis.press('Enter')
  await thesis.type('Two words')
  expect(await thesis.caret()).toEqual([1, 9])
  await thesis.press('Control+Backspace')
  await textReads(device, [thesis], ['One', 'Two '])
})

test('A command that is not built yet says so, and leaves the text as it is', async ({ device, thesis }) => {
  const { page } = thesis.window
  await thesis.type('Hello')
  await page.keyboard.press('Control+z')
  await expect(page.getByText(NOT_BUILT).first()).toBeVisible()
  await textReads(device, [thesis], ['Hello'])
})
