// E18.13, rule "claudia says so when the file of an open document goes away" (doc/specs/e18-13/one-file.feature): the
// person deletes, replaces or renames the file in the working folder while its window is open.
import { copyFileSync, readFileSync, renameSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { IDLE_PASSED_MS, keptParagraphs, shownDocument, startScenarioDevice, waitForText } from '../harness/composes-window.js'

/** How long a change in the folder may take to show: a look at the folder, a second to settle, and another look. */
const FOLLOWED_MS = 15_000

type OpenWindow = (device: HarnessDevice) => Promise<HarnessWindow>

const text = (window: HarnessWindow) => window.page.getByTestId('text')
const screen = (window: HarnessWindow) => window.page.getByRole('alertdialog')
const button = (window: HarnessWindow, name: string) => screen(window).getByRole('button', { name, exact: true })
const file = (device: HarnessDevice, name = 'Thesis.claudia') => join(device.workingFolder, name)

/** Puts the file `other` in place of `open`, as a person does: Windows lets nobody move a file over one that is open. */
function putInPlaceOf(open: string, other: string): void {
  rmSync(open)
  renameSync(other, open)
}

/** Types `words` at the end of the text, and waits until the device keeps `whole`. */
async function type(device: HarnessDevice, window: HarnessWindow, words: string, whole: string): Promise<void> {
  const doc = await shownDocument(window)
  await text(window).click()
  await window.page.keyboard.press('End')
  await window.page.keyboard.type(words)
  await expect.poll(() => keptParagraphs(device, doc), { timeout: IDLE_PASSED_MS }).toEqual([whole])
}

/** Ana's window open on a new document `name` that reads `words`, kept. */
async function open(device: HarnessDevice, openWindow: OpenWindow, name: string, words: string): Promise<HarnessWindow> {
  const window = await openWindow(device)
  const { page } = window
  await page.goto(`${device.url}/`)
  await page.fill('input[name=document]', name)
  await page.fill('input[name=user]', device.author)
  await page.fill('input[name=password]', 'Thesis-2027')
  await page.getByRole('button', { name: 'Create document' }).click()
  await waitForText(window)
  await type(device, window, words, words)
  return window
}

/** The screen has the keyboard; what is typed on changes nothing behind it, and presses none of its buttons. */
async function takesNoTyping(window: HarnessWindow, reads: string): Promise<void> {
  await expect(screen(window)).toBeFocused()
  await window.page.keyboard.type('x y')
  await window.page.keyboard.press('Enter')
  await expect(screen(window)).toBeVisible()
  await expect(text(window)).toHaveText(reads)
}

test('[must not break: E18.13] The file is deleted while Ana has it open', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await open(ana, openWindow, 'Thesis', 'Hello world')
  rmSync(file(ana))
  await expect(screen(window)).toContainText('The file of “Thesis” is gone', { timeout: FOLLOWED_MS })
  await takesNoTyping(window, 'Hello world')
  expect(ana.filesSeen()).toEqual([])

  // Her window holds the last copy of the text. What the clipboard is given is read where the page gives it.
  await window.page.evaluate(() => {
    const given = globalThis as { given?: string }
    navigator.clipboard.writeText = (words) => {
      given.given = words
      return Promise.resolve()
    }
  })
  await button(window, 'Copy the text').click()
  await expect(screen(window).getByRole('status')).toHaveText('The text is on the clipboard.')
  expect(await window.page.evaluate(() => (globalThis as { given?: string }).given)).toBe('Hello world')

  await button(window, 'Back to the documents').click()
  await expect(window.page.getByText('Nothing yet. Create the first document.')).toBeVisible({ timeout: FOLLOWED_MS })
})

test('[must not break: E18.13] The file is replaced while Ana has it open', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await open(ana, openWindow, 'Thesis', 'Hello')
  const backup = join(ana.data, 'backup')
  copyFileSync(file(ana), backup)
  await type(ana, window, ' world', 'Hello world')
  const put = readFileSync(backup)
  putInPlaceOf(file(ana), backup)
  await expect(screen(window)).toContainText('The file of “Thesis” was replaced', { timeout: FOLLOWED_MS })
  await takesNoTyping(window, 'Hello world')
  expect(readFileSync(file(ana)).equals(put)).toBe(true)

  await button(window, 'Open the new file').click()
  await expect(screen(window)).toHaveCount(0, { timeout: FOLLOWED_MS })
  await expect(text(window)).toHaveText('Hello')
  await type(ana, window, ' again', 'Hello again')
})

test("Another document's file is put in its place", async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const other = await open(ana, openWindow, 'Notes', 'Milk')
  await other.page.close()
  const window = await open(ana, openWindow, 'Thesis', 'Hello world')
  const asked = window.page.waitForResponse((answer) => answer.url().endsWith('/files'), { timeout: FOLLOWED_MS })
  putInPlaceOf(file(ana), file(ana, 'Notes.claudia'))
  await expect(screen(window)).toContainText('The file of “Thesis” was replaced', { timeout: FOLLOWED_MS })
  await (await asked).finished()
  await expect(button(window, 'Copy the text')).toBeVisible()
  await expect(button(window, 'Open the new file')).toHaveCount(0)
})

test('The file is only renamed', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const window = await open(ana, openWindow, 'Thesis', 'Hello')
  const doc = await shownDocument(window)
  renameSync(file(ana), file(ana, 'Old.claudia'))
  // Typing goes on once the window is connected again, by itself.
  await expect
    .poll(
      async () => {
        await text(window).click()
        await window.page.keyboard.press('End')
        await window.page.keyboard.type('!')
        return (await keptParagraphs(ana, doc).catch(() => [''])).join('')
      },
      { timeout: IDLE_PASSED_MS + FOLLOWED_MS },
    )
    .toContain('Hello!')
  await expect(screen(window)).toHaveCount(0)
  expect(ana.filesSeen()).toEqual(['Old.claudia'])
})
