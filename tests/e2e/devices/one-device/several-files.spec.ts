// E18.13, rule "When a document has several files, claudia asks on opening which way to go on"
// (doc/specs/e18-13/one-file.feature): the person opens the document from the front page, and the dialog asks once.
import { appendFileSync, copyFileSync, mkdirSync, readFileSync, readdirSync, renameSync } from 'node:fs'
import { join, sep } from 'node:path'
import type { Locator } from '@playwright/test'
import { expect, test, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { IDLE_PASSED_MS, keptParagraphs, makeScenarioDevice, shownDocument, startScenarioDevice, waitForText } from '../harness/composes-window.js'

/** How long a change in the folder may take to show: a look, a second to settle, another look, and the page's refresh. */
const FOLLOWED_MS = 15_000
const [USED, COPY] = ['Thesis.claudia', 'Thesis copy.claudia']

type OpenWindow = (device: HarnessDevice) => Promise<HarnessWindow>

/** The front page of `device`, its form filled in for "Thesis". */
async function frontPage(device: HarnessDevice, openWindow: OpenWindow): Promise<HarnessWindow> {
  const window = await openWindow(device)
  await window.page.goto(`${device.url}/`)
  await window.page.fill('input[name=document]', 'Thesis')
  await window.page.fill('input[name=user]', device.author)
  await window.page.fill('input[name=password]', 'Thesis-2027')
  return window
}

const pressOpen = (window: HarnessWindow) => window.page.locator('main').getByRole('button', { name: 'Open', exact: true }).first().click()
const dialog = (window: HarnessWindow) => window.page.getByRole('dialog', { name: /^“Thesis” has \d+ files$/ })
const chosen = (asked: Locator) => asked.getByLabel('File to go on with')
const text = (window: HarnessWindow) => window.page.getByTestId('text')
const inFolder = (device: HarnessDevice, name: string) => join(device.workingFolder, name)
const setAside = (device: HarnessDevice) => readdirSync(inFolder(device, 'Set aside')).sort()

/** Types `words` at the end of the open window's text, and waits until the device keeps `whole`. */
async function type(device: HarnessDevice, window: HarnessWindow, words: string, whole: string): Promise<void> {
  const doc = await shownDocument(window)
  await text(window).click()
  await window.page.keyboard.press('End')
  await window.page.keyboard.type(words)
  await expect.poll(() => keptParagraphs(device, doc), { timeout: IDLE_PASSED_MS }).toEqual([whole])
}

/** Ana's "Thesis" with two files: the one she used reads "Hello world", the copy made before "Hello". */
async function twoFiles(device: HarnessDevice, openWindow: OpenWindow): Promise<void> {
  const window = await frontPage(device, openWindow)
  await window.page.getByRole('button', { name: 'Create document' }).click()
  await waitForText(window)
  await type(device, window, 'Hello', 'Hello')
  copyFileSync(inFolder(device, USED), join(device.data, 'copy'))
  await type(device, window, ' world', 'Hello world')
  await window.page.close()
  renameSync(join(device.data, 'copy'), inFolder(device, COPY))
}

/** Ana's device with two files of "Thesis", and its front page once claudia knows both. */
async function asking(devices: Parameters<typeof startScenarioDevice>[0], openWindow: OpenWindow): Promise<[HarnessDevice, HarnessWindow, Locator]> {
  const ana = await startScenarioDevice(devices)
  await twoFiles(ana, openWindow)
  await ana.says(/two claudia files hold one document/)
  await new Promise((later) => setTimeout(later, 1500)) // the copy settles
  const window = await frontPage(ana, openWindow)
  return [ana, window, dialog(window)]
}

test('The front page stays quiet', async ({ devices, openWindow }) => {
  const [, window, asked] = await asking(devices, openWindow)
  await expect(window.page.getByTestId('server-documents').getByRole('button', { name: /^Thesis/ })).toHaveCount(1)
  await expect(window.page.getByText(/files|copy|conflict/i).filter({ visible: true })).toHaveCount(0)
  await expect(asked).toHaveCount(0)
})

test('[must not break: E18.13] Ana goes on with the file she used', async ({ devices, openWindow }) => {
  const [ana, window, asked] = await asking(devices, openWindow)
  const copy = readFileSync(inFolder(ana, COPY))
  await pressOpen(window)
  await expect(asked).toContainText(`Two files in ana${sep}Claudia are copies of this document`)
  await expect(chosen(asked)).toHaveValue(USED)
  await expect(chosen(asked).locator('option:checked')).toHaveText(/^Thesis\.claudia · in use, changed (just now|\d+ min ago)$/)
  await asked.getByRole('button', { name: 'Open' }).click()
  await waitForText(window)
  await expect(text(window)).toContainText('Hello world')
  expect(ana.filesSeen()).toEqual(['Set aside', USED])
  expect(setAside(ana)).toEqual([COPY])
  expect(readFileSync(join(ana.workingFolder, 'Set aside', COPY)).equals(copy)).toBe(true)

  const next = await frontPage(ana, openWindow)
  await pressOpen(next)
  await waitForText(next)
  await expect(text(next)).toContainText('Hello world')
})

test('Ana goes on with the other file, by the keyboard alone', async ({ devices, openWindow }) => {
  const [ana, window, asked] = await asking(devices, openWindow)
  await window.page.locator('input[name=password]').press('Enter')
  await expect(asked).toBeVisible()
  await chosen(asked).focus()
  await chosen(asked).selectOption(COPY)
  await window.page.keyboard.press('Tab')
  await expect(asked.getByRole('button', { name: 'Open' })).toBeFocused()
  await window.page.keyboard.press('Enter')
  await waitForText(window)
  await expect(text(window)).toContainText('Hello')
  await expect(text(window)).not.toContainText('world')
  expect(ana.filesSeen()).toEqual(['Set aside', COPY])
  await type(ana, window, ' again', 'Hello again')
})

test('claudia has used none of ten files, so Ben chooses', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  await twoFiles(ana, openWindow)
  const ben = makeScenarioDevice(devices)
  mkdirSync(ben.workingFolder, { recursive: true })
  for (let n = 1; n < 10; n++) copyFileSync(inFolder(ana, COPY), inFolder(ben, `Copy ${String(n)}.claudia`))
  copyFileSync(inFolder(ana, USED), inFolder(ben, 'Newest.claudia'))
  await ben.start()
  const window = await frontPage(ben, openWindow)
  await expect(window.page.getByTestId('server-documents').getByRole('button', { name: /^Thesis/ })).toHaveCount(1, { timeout: FOLLOWED_MS })
  await pressOpen(window)
  const asked = dialog(window)
  await expect(asked).toContainText(`10 files in ben${sep}Claudia`)
  await expect(chosen(asked)).toHaveValue('')
  await expect(asked.getByRole('button', { name: 'Open' })).toBeDisabled()
  await expect(chosen(asked).locator('option')).toHaveCount(11)
  await expect(chosen(asked).locator('option').nth(1)).toHaveText(/^Newest\.claudia · changed /)
  await chosen(asked).selectOption('Newest.claudia')
  await asked.getByRole('button', { name: 'Open' }).click()
  await waitForText(window)
  await expect(text(window)).toContainText('Hello world')
  expect(ben.filesSeen()).toEqual(['Newest.claudia', 'Set aside'])
  expect(setAside(ben)).toHaveLength(9)
})

test('Ana cancels, and merging is offered but not built yet', async ({ devices, openWindow }) => {
  const [ana, window, asked] = await asking(devices, openWindow)
  await pressOpen(window)
  await asked.getByLabel('Merge both into one').check()
  await asked.getByRole('button', { name: 'Open' }).click()
  await expect(asked.getByRole('alert')).toHaveText('This is not in this build yet.')
  await asked.getByRole('button', { name: 'Cancel' }).click()
  await expect(asked).toHaveCount(0)
  await pressOpen(window)
  await expect(asked).toBeVisible()
  await window.page.keyboard.press('Escape')
  await expect(asked).toHaveCount(0)
  await expect(text(window)).toHaveCount(0)
  expect(ana.filesSeen()).toEqual([COPY, USED])
})

test('[must not break: E18.13] The chosen file does not open', async ({ devices, openWindow }) => {
  const [ana, window, asked] = await asking(devices, openWindow)
  const choose = async () => {
    await chosen(asked).selectOption(COPY)
    await asked.getByRole('button', { name: 'Open' }).click()
  }
  window.expectedErrors.push('409 (Conflict)') // the refusal, which a browser logs
  await pressOpen(window)
  await expect(asked).toBeVisible() // a copy that changes before it is asked about is not offered
  const whole = readFileSync(inFolder(ana, COPY))
  appendFileSync(inFolder(ana, COPY), 'damaged\nmore\n')
  await new Promise((later) => setTimeout(later, 3500)) // the change settles
  await choose()
  await expect(asked.getByRole('alert')).toHaveText('Thesis copy.claudia cannot be opened. No file was moved. Choose another one.')
  expect(ana.filesSeen()).toEqual([COPY, USED])
  expect(readFileSync(inFolder(ana, COPY)).subarray(0, whole.length).equals(whole)).toBe(true)
  await chosen(asked).selectOption(USED)
  await asked.getByRole('button', { name: 'Open' }).click()
  await waitForText(window)
  await expect(text(window)).toContainText('Hello world')
})

test('Taking one file away by hand', async ({ devices, openWindow }) => {
  const [ana, window] = await asking(devices, openWindow)
  renameSync(inFolder(ana, COPY), join(ana.data, COPY))
  await pressOpen(window)
  await waitForText(window)
  await expect(text(window)).toContainText('Hello world')
  expect(ana.filesSeen()).toEqual([USED])
})
