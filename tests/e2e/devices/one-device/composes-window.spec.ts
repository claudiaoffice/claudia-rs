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

test('Ana uses a command that is not built yet', async ({ device, thesis }) => {
  const { page } = thesis.window
  await thesis.type('Hello')
  await page.getByTestId('style-button').click()
  await page.getByRole('option', { name: 'Body text' }).click()
  await expect(page.getByText(NOT_BUILT).first()).toBeVisible()
  await page.locator('.toast').click() // it goes away
  await expect(page.locator('.toast')).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(page.getByText(NOT_BUILT).first()).toBeVisible()
  await textReads(device, [thesis], ['Hello'])
})

test('Another text opens from inside the window', async ({ device, openWindow, thesis }) => {
  await thesis.type('Hello')
  await textReads(device, [thesis], ['Hello'])
  const { page } = await openWindow(device)
  await page.goto(`${device.url}/`)
  await page.fill('input[name=document]', 'Letter')
  await page.fill('input[name=user]', 'Ana')
  await page.fill('input[name=password]', 'Thesis-2027')
  await page.getByRole('button', { name: 'Create document' }).click()
  await expect(page.locator('h1[data-document]')).toHaveText('Letter')
  await page.getByRole('menuitem', { name: 'File' }).click()
  await page.getByRole('menuitem', { name: 'Open', exact: true }).click()
  await page.getByRole('menuitem', { name: /^Document…/ }).click()
  const dialog = page.getByRole('dialog', { name: 'Open' })
  await expect(dialog.locator('input[name=document]')).toHaveValue('Letter') // the list has come, with the names
  await dialog.locator('input[name=document]').fill('Thesis')
  await dialog.locator('input[name=user]').fill('Ana')
  await dialog.locator('input[name=password]').fill('Thesis-2027')
  await dialog.getByRole('button', { name: 'Open', exact: true }).click()
  await expect(page.locator('h1[data-document]')).toHaveText('Thesis')
  await expect(page.getByTestId('text')).toContainText('Hello')
})
