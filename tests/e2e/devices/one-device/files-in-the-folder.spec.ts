// E18.13, rule "A file put into the working folder is a document there" (doc/specs/e18-13/one-file.feature): what a
// person does to the files while claudia runs shows on the front page, without a reload or a restart.
import { copyFileSync, renameSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { IDLE_PASSED_MS, keptParagraphs, shownDocument, startScenarioDevice, waitForText } from '../harness/composes-window.js'

/** How long a change in the folder may take to show: a look at the folder, a second to settle, another look, and the
 *  page's next refresh. */
const FOLLOWED_MS = 15_000

/** Fills in the front page's form, and presses `button`: the text's window. */
async function enter(window: HarnessWindow, button: 'Create document' | 'Open'): Promise<void> {
  const { page } = window
  await page.fill('input[name=document]', 'Thesis')
  await page.fill('input[name=user]', window.device.author)
  await page.fill('input[name=password]', 'Thesis-2027')
  await page.getByRole('button', { name: button, exact: true }).click()
  await waitForText(window)
}

/** Ana's "Thesis", reading `text` and kept; its id. The window is closed again. */
async function thesis(device: HarnessDevice, openWindow: (device: HarnessDevice) => Promise<HarnessWindow>, text: string): Promise<string> {
  const window = await openWindow(device)
  await window.page.goto(`${device.url}/`)
  await enter(window, 'Create document')
  const doc = await shownDocument(window)
  await window.page.getByTestId('text').click()
  await window.page.keyboard.type(text)
  await expect.poll(() => keptParagraphs(device, doc), { timeout: IDLE_PASSED_MS }).toEqual([text])
  await window.page.close()
  return doc
}

const listed = (window: HarnessWindow) => window.page.getByTestId('server-documents').getByRole('button', { name: /^Thesis/ })

test("[must not break: E18.13] Ben puts Ana's file into his working folder while his claudia runs", async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const ben = await startScenarioDevice(devices)
  const front = await openWindow(ben)
  await front.page.goto(`${ben.url}/`)
  await expect(front.page.getByText('Nothing yet. Create the first document.')).toBeVisible()
  const doc = await thesis(ana, openWindow, 'Hello world')
  ben.copyDocumentFrom(ana, doc)
  await expect(listed(front)).toHaveCount(1, { timeout: FOLLOWED_MS })
  await enter(front, 'Open')
  expect(await shownDocument(front)).toBe(doc)
  await expect(front.page.getByTestId('text')).toContainText('Hello world')
})

test('A renamed file is still the same document, also in a window open on it', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const doc = await thesis(ana, openWindow, 'Hello world')
  const open = await openWindow(ana)
  await open.page.goto(`${ana.url}/`)
  await enter(open, 'Open')
  renameSync(join(ana.workingFolder, 'Thesis.claudia'), join(ana.workingFolder, 'Old.claudia'))
  const front = await openWindow(ana)
  await front.page.goto(`${ana.url}/`)
  await expect(listed(front)).toHaveCount(1, { timeout: FOLLOWED_MS })
  await expect
    .poll(
      async () => {
        await open.page.getByTestId('text').click()
        await open.page.keyboard.type('!')
        return (await keptParagraphs(ana, doc).catch(() => [''])).join('')
      },
      { timeout: IDLE_PASSED_MS + FOLLOWED_MS },
    )
    .toContain('!')
  expect(ana.filesSeen()).toEqual(['Old.claudia'])
})

test('A file taken out of the folder leaves the front page', async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  await thesis(ana, openWindow, 'Hello world')
  const front = await openWindow(ana)
  await front.page.goto(`${ana.url}/`)
  await expect(listed(front)).toHaveCount(1)
  renameSync(join(ana.workingFolder, 'Thesis.claudia'), join(ana.data, 'Thesis.claudia'))
  await expect(listed(front)).toHaveCount(0, { timeout: FOLLOWED_MS })
})

test("[must not break: E18.13] Yesterday's backup shows yesterday's text", async ({ devices, openWindow }) => {
  const ana = await startScenarioDevice(devices)
  const doc = await thesis(ana, openWindow, 'Hello')
  const [file, backup] = [join(ana.workingFolder, 'Thesis.claudia'), join(ana.data, 'backup')]
  copyFileSync(file, backup)
  const window = await openWindow(ana)
  await window.page.goto(`${ana.url}/`)
  await enter(window, 'Open')
  await window.page.getByTestId('text').click()
  await window.page.keyboard.press('End')
  await window.page.keyboard.type(' world')
  await expect.poll(() => keptParagraphs(ana, doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  await window.page.close()

  copyFileSync(backup, file)
  await expect.poll(() => keptParagraphs(ana, doc).catch(() => []), { timeout: FOLLOWED_MS }).toEqual(['Hello'])
  const again = await openWindow(ana)
  await again.page.goto(`${ana.url}/`)
  await enter(again, 'Open')
  await expect(again.page.getByTestId('text')).toContainText('Hello')
  await expect(again.page.getByTestId('text')).not.toContainText('world')
  await again.page.getByTestId('text').click()
  await again.page.keyboard.press('End')
  await again.page.keyboard.type(' again')
  await expect(again.page.getByTestId('text')).toContainText('Hello again')
})
