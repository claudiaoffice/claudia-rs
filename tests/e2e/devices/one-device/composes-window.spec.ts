// E18.2 (doc/specs/e18-2/typing-with-history.feature): the composes window as it is designed, on a real device.
import { expect, test as base } from '../harness/fixtures.js'
import { ComposesWindow, SHOW_MS, startScenarioDevice, textReads } from '../harness/composes-window.js'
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
  await expect(page.locator('.toast')).toHaveCount(0) // nothing says so before she asks for something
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
  await expect(page.locator('.toast')).toHaveText(NOT_BUILT)
  await page.locator('.toast').click() // it goes away
  await expect(page.locator('.toast')).toHaveCount(0)
  await page.keyboard.press('Control+z')
  await expect(page.locator('.toast')).toHaveText(NOT_BUILT)
  await textReads(device, [thesis], ['Hello'])
})

test('A letter composed of two keys goes where the caret is, also inside a word', async ({ device, thesis, browserName }) => {
  test.skip(browserName !== 'chromium', 'only Chromium lets a test compose letters')
  const { page } = thesis.window
  await thesis.type('abcdef')
  await thesis.press('ArrowLeft', 3)
  const keyboard = await page.context().newCDPSession(page)
  await keyboard.send('Input.imeSetComposition', { text: '´', selectionStart: 1, selectionEnd: 1 })
  await keyboard.send('Input.insertText', { text: 'é' })
  await thesis.type('x')
  await textReads(device, [thesis], ['abcéxdef'])
})

test('A long text pasted in does not hold the window up', async ({ thesis, browserName }) => {
  test.skip(browserName !== 'chromium', 'Firefox gives the page no text of a paste that a test makes')
  const took = await thesis.window.page.evaluate(() => {
    const data = new DataTransfer()
    data.setData('text/plain', Array.from({ length: 200 }, () => 'lorem ipsum dolor '.repeat(25)).join('\n'))
    const from = performance.now()
    document.querySelector('[data-testid=text]')?.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }))
    return performance.now() - from
  })
  expect((await thesis.paragraphs()).length).toBe(200)
  expect(took).toBeLessThan(5000) // under a second as a rule; 27 s when each line drew the whole text
})

test('What Ana types in the chat stays there when the connection to her device comes back', async ({ device, thesis }) => {
  const { page } = thesis.window
  await thesis.type('Hello')
  await textReads(device, [thesis], ['Hello'])
  const chat = page.getByRole('combobox', { name: 'chat message' })
  await chat.click()
  expect(await device.stop()).toBe(0)
  await expect.poll(() => thesis.bar()).toContain('The connection to your device was lost')
  await device.start()
  await expect.poll(() => thesis.bar(), { timeout: SHOW_MS }).toBe('')
  await expect(page.getByTestId('text')).toHaveAttribute('aria-busy', 'false')
  await page.keyboard.type('later')
  await expect(chat).toHaveText('later')
  expect(await thesis.paragraphs()).toEqual(['Hello'])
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
