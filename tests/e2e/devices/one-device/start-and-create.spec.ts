// E18.2, rule "From starting claudia to an empty text" (doc/specs/e18-2/typing-with-history.feature): a real device and
// the web build, opened at its plain address, as a person who just started claudia opens it.
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test as base, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { IDLE_PASSED_MS, keptParagraphs, SHOW_MS, shownDocument, startScenarioDevice, waitForText } from '../harness/composes-window.js'
import { fillInDocumentForm } from '../harness/signing-in.js'

const test = base.extend<{ device: HarnessDevice; front: HarnessWindow }>({
  device: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  front: async ({ device, openWindow }, use) => {
    const window = await openWindow(device)
    await window.page.goto(`${device.url}/`)
    await use(window)
  },
})

/** Creates the document `name` as `user`, lands in its window, and returns its id. */
async function create(window: HarnessWindow, name: string, user: string): Promise<string> {
  await fillInDocumentForm(window.page, name, user)
  await window.page.getByRole('button', { name: 'Create document' }).click()
  await waitForText(window)
  return shownDocument(window)
}

test('Starting claudia shows the front page of composes', async ({ front: { page } }) => {
  await expect(page.getByRole('heading', { name: 'Write together.' })).toBeVisible()
  await expect(page.getByText('Nothing yet. Create the first document.')).toBeVisible()
})

test('[must not break: E18.2] Creating a text at the plain address opens it under the names typed', async ({ front }) => {
  await create(front, 'Thesis', 'Cleo')
  await expect(front.page.getByRole('heading', { level: 1 })).toHaveText('Thesis')
  await expect(front.page).toHaveTitle(/Thesis/)
  await expect(front.page.getByTitle('Cleo (you)')).toBeVisible()
  await expect(front.page.getByTestId('text')).toBeFocused()
})

test('The text is in the list and opens again after claudia was restarted', async ({ device, front, openWindow }) => {
  const doc = await create(front, 'Thesis', 'Cleo')
  await front.page.getByTestId('text').click()
  await front.page.keyboard.type('Hello world')
  await expect(front.page.getByTestId('text')).toContainText('Hello world')
  await expect.poll(() => keptParagraphs(device, doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  await front.page.close()
  expect(await device.stop()).toBe(0)
  await device.start()

  const again = await openWindow(device)
  await again.page.goto(`${device.url}/`)
  await again.page.getByTestId('server-documents').getByRole('button', { name: /^Thesis/ }).click()
  await expect(again.page.locator('input[name=document]')).toHaveValue('Thesis')
  await fillInDocumentForm(again.page, 'Thesis', 'Cleo')
  await again.page.getByRole('button', { name: 'Open', exact: true }).click()
  await waitForText(again)
  expect(await shownDocument(again)).toBe(doc)
  await expect(again.page.getByRole('heading', { level: 1 })).toHaveText('Thesis')
  await expect(again.page.getByTitle('Cleo (you)')).toBeVisible()
  await expect(again.page.getByTestId('text')).toContainText('Hello world', { timeout: SHOW_MS })
})

// E18.12 (doc/specs/e18-12/linux-client.feature): in the browser it was always empty.
test('A text that was opened here is under the documents opened before, until its file is gone', async ({ device, front: { page }, front }) => {
  const before = page.locator('.mine')
  await expect(before).toContainText('Nothing opened here yet.')
  const doc = await create(front, 'Thesis', 'Ana')
  await page.goto(`${device.url}/`)
  await expect(before.getByTitle(doc, { exact: true })).toContainText('Thesis')
  await expect(before.getByRole('listitem')).toHaveCount(1)

  expect(await device.stop()).toBe(0)
  rmSync(join(device.workingFolder, 'Thesis.claudia'))
  await device.start()
  await page.goto(`${device.url}/`)
  await expect(before).toContainText('Nothing opened here yet.')
})

// Must not break: E18.13 (doc/specs/e18-13/one-file.feature).
test('[must not break: E18.13] Ana finds exactly one file for her document', async ({ device, front, openWindow }) => {
  const doc = await create(front, 'Thesis', 'Ana')
  expect(device.filesSeen()).toEqual(['Thesis.claudia'])
  await front.page.getByTestId('text').click()
  await front.page.keyboard.type('Hello world')
  await expect.poll(() => keptParagraphs(device, doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  await front.page.close()
  expect(device.filesSeen()).toEqual(['Thesis.claudia'])

  const second = await openWindow(device)
  await second.page.goto(`${device.url}/`)
  await create(second, 'Thesis', 'Ana')
  expect(device.filesSeen()).toEqual(['Thesis 2.claudia', 'Thesis.claudia'])
  const again = await openWindow(device)
  await again.page.goto(`${device.url}/`)
  await expect(again.page.getByTestId('server-documents').getByRole('button', { name: /^Thesis/ })).toHaveCount(2)
})

test('Of two texts of one name, the one chosen from the list is opened', async ({ device, front, openWindow }) => {
  const older = await create(front, 'Letter', 'Ana')
  const second = await openWindow(device)
  await second.page.goto(`${device.url}/`)
  const newer = await create(second, 'Letter', 'Ana')
  expect(newer).not.toBe(older)

  const again = await openWindow(device)
  await again.page.goto(`${device.url}/`)
  await fillInDocumentForm(again.page, 'Letter', 'Ana')
  await again.page.getByRole('button', { name: 'Open', exact: true }).click()
  await expect(again.page.getByRole('alert')).toHaveText('More than one document is called “Letter”. Choose one from the list.')
  await again.page.getByTestId('server-documents').getByTitle(older, { exact: true }).click()
  await again.page.getByRole('button', { name: 'Open', exact: true }).click()
  await waitForText(again)
  expect(await shownDocument(again)).toBe(older)
})

test('A collection keeps the text put in it, whatever it is called, and not another of the same name', async ({ device, front, openWindow }) => {
  const kept = await create(front, 'My first letter', 'Ana')
  const second = await openWindow(device)
  await second.page.goto(`${device.url}/`)
  const other = await create(second, 'My first letter', 'Ana')

  const { page } = await openWindow(device)
  await page.goto(`${device.url}/`)
  const row = (doc: string) => page.getByTestId('server-documents').getByRole('listitem').filter({ has: page.getByTitle(doc, { exact: true }) })
  await row(kept).getByRole('button', { name: /collection/i }).click()
  await page.locator('.collection-menu input[type=text], .collection-menu input:not([type])').fill('Letters')
  await page.keyboard.press('Enter')
  const isIn = async (doc: string) => {
    await page.getByTestId('server-documents').getByTitle(doc, { exact: true }).click()
    return page.locator('.in-collections input').first().isChecked()
  }
  expect(await isIn(kept)).toBe(true)
  expect(await isIn(other)).toBe(false)
})
