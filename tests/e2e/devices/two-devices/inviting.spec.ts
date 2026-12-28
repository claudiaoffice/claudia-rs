// E18.14, the rules "I invite someone with a one-time code" and "What someone may do is what I chose"
// (doc/specs/e18-14/sharing.feature, Taiga #1214), in the windows of both. That a code used on two devices lets nobody in, what
// each device takes of it and in which order is tested without a browser too (`crates/claudia-server/tests/syncing/invited.rs`).
import type { Page } from '@playwright/test'
import { expect, test, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice, HarnessDevices } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, makeScenarioDevice, waitForText } from '../harness/composes-window.js'
import { fillInDocumentForm } from '../harness/signing-in.js'

// Each name with a password or a code is tried for about half a second on purpose (D3192), longer in a debug build, and these
// tests try many.
test.describe.configure({ timeout: 180_000 })

type OpenWindow = (device: HarnessDevice) => Promise<HarnessWindow>

/** How long a code may take to be tried, which is slow on purpose, on a computer that is busy too. */
const TRIED_MS = 30_000
/** How long news may take from one device to the other's windows. */
const HEARD_MS = 15_000

/** Ana's device, on which she has "Thesis" open, which reads "Hello world". */
async function anaWithThesis(devices: HarnessDevices, openWindow: OpenWindow): Promise<{ ana: HarnessDevice; anas: ComposesWindow }> {
  const ana = makeScenarioDevice(devices)
  await ana.start()
  const anas = await ComposesWindow.create(await openWindow(ana), 'Thesis', "Ana's window")
  await anas.write('Hello world')
  await expect.poll(() => keptParagraphs(ana, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  return { ana, anas }
}

async function openShare(page: Page) {
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Manage' }).click()
  await page.getByRole('menuitem', { name: /^Share/ }).click()
  return page.getByRole('dialog', { name: 'Share this document' })
}

/** Ana invites `name` in her window, and closes the Share window: the code she was shown. */
async function invite(page: Page, name: string, may = 'edit'): Promise<string> {
  const share = await openShare(page)
  await share.getByLabel('Name').fill(name)
  await share.getByLabel('May').selectOption({ label: may })
  await share.getByRole('button', { name: 'Invite', exact: true }).click()
  const invited = page.getByRole('dialog', { name: `${name} is invited` })
  const code = await invited.getByTestId('one-time-code').innerText()
  expect(code).toMatch(/^[0-9A-Z]{4}-[0-9A-Z]{4}$/)
  await invited.getByRole('button', { name: 'Done' }).click()
  await expect(share.getByRole('listitem').filter({ hasText: name })).toContainText('invited, hasn’t opened it yet')
  await share.getByRole('button', { name: 'Done' }).click()
  return code
}

/** Fills in the front page of `device` with a code, and presses Open. */
async function openWithCode({ page, device }: HarnessWindow, user: string, code: string): Promise<void> {
  await page.goto(`${device.url}/?app=composes`)
  await page.getByRole('button', { name: 'I have a one-time code' }).click()
  await fillInDocumentForm(page, 'Thesis', user)
  await page.getByLabel('One-time code').fill(code)
  await page.getByRole('button', { name: 'Open', exact: true }).click()
}

test('[must not break: E18.14] Ben comes in with his code and chooses his own password', async ({ devices, openWindow }) => {
  const { ana, anas } = await anaWithThesis(devices, openWindow)
  const code = await invite(anas.window.page, 'Ben')
  const ben = makeScenarioDevice(devices)
  await ben.start()
  await ana.connectTo(ben, anas.doc)
  const front = await openWindow(ben)
  // A code mistyped is said at its field, and small letters and no dash are taken.
  await openWithCode(front, 'Ben', 'AAAA-AAAA')
  await expect(front.page.getByRole('alert')).toHaveText('This isn’t the code for Ben. Check the code and the name.', { timeout: TRIED_MS })
  await front.page.getByLabel('One-time code').fill(code.replace('-', '').toLowerCase())
  await front.page.getByRole('button', { name: 'Open', exact: true }).click()
  await waitForText(front)
  await expect(front.page.getByTestId('text')).toContainText('Hello world', { timeout: SHOW_MS })
  await front.page.close()

  // From then on it is his password, also after a restart; and what he writes reaches Ana.
  expect(await ben.stop()).toBe(0)
  await ben.start()
  const bens = await ComposesWindow.open(await openWindow(ben), anas.doc, "Ben's window")
  await bens.caretAfter('Hello')
  await bens.type(' Ana,')
  await expect.poll(() => anas.paragraphs(), { timeout: HEARD_MS }).toEqual(['Hello Ana, world'])
  const share = await openShare(anas.window.page)
  await expect(share.getByRole('listitem')).toHaveText(['Ana · youowner', 'Benedit'])

  // The code works once.
  const again = await openWindow(ben)
  await bens.close()
  expect(await ben.stop()).toBe(0)
  await ben.start()
  await openWithCode(again, 'Ben', code)
  await expect(again.page.getByRole('alert')).toHaveText('This code has already been used. If that wasn’t you, tell the person who invited you.', { timeout: TRIED_MS })
})

test('A lost code is replaced, and a name is taken only once', async ({ devices, openWindow }) => {
  const { ana, anas } = await anaWithThesis(devices, openWindow)
  const { page } = anas.window
  const lost = await invite(page, 'Ben')
  const share = await openShare(page)
  await share.getByLabel('Name').fill('ben')
  await share.getByRole('button', { name: 'Invite', exact: true }).click()
  await expect(share.getByRole('alert')).toHaveText('There is already a ben in this document. Choose another name, such as “ben K”.')
  await expect(share.getByLabel('Name')).toBeFocused()

  await share.getByRole('button', { name: 'New code for Ben…' }).click()
  await page.getByRole('dialog', { name: 'Make a new code for Ben?' }).getByRole('button', { name: 'Make a new code' }).click()
  const made = page.getByRole('dialog', { name: 'A new code for Ben' })
  const code = await made.getByTestId('one-time-code').innerText()
  expect(code).not.toBe(lost)
  await made.getByRole('button', { name: 'Done' }).click()
  await expect(share.getByRole('listitem')).toHaveCount(2)

  const ben = makeScenarioDevice(devices)
  await ben.start()
  await ana.connectTo(ben, anas.doc)
  const front = await openWindow(ben)
  await openWithCode(front, 'Ben', lost)
  await expect(front.page.getByRole('alert')).toHaveText('This code has been replaced by a newer one. Ask for the new code.', { timeout: TRIED_MS })
  await front.page.getByLabel('One-time code').fill(code)
  await front.page.getByRole('button', { name: 'Open', exact: true }).click()
  await waitForText(front)
})

test('The code was used on two devices that had not met: neither is in, and Ben can copy what he wrote', async ({ devices, openWindow }) => {
  const { ana, anas } = await anaWithThesis(devices, openWindow)
  const code = await invite(anas.window.page, 'Ben')
  await anas.close()
  expect(await ana.stop()).toBe(0)
  const [ben, stranger] = [makeScenarioDevice(devices), makeScenarioDevice(devices)]
  const windows: HarnessWindow[] = []
  for (const device of [ben, stranger]) {
    device.copyDocumentFrom(ana, anas.doc)
    await device.start()
    const window = await openWindow(device)
    await openWithCode(window, 'Ben', code)
    await waitForText(window)
    windows.push(window)
  }
  const [bens] = windows as [HarnessWindow, HarnessWindow]
  await bens.page.getByTestId('text').click()
  await bens.page.keyboard.press('End')
  await bens.page.keyboard.type(' from Ben')
  await expect.poll(async () => (await keptParagraphs(ben, anas.doc)).join(), { timeout: IDLE_PASSED_MS }).toBe('Hello world')

  await ana.start()
  for (const device of [ben, stranger]) await device.connectTo(ana, anas.doc)
  // Both have come before she signs in: her laptop says nothing until then.
  const again = await ComposesWindow.open(await openWindow(ana), anas.doc, "Ana's window")
  for (const { page } of windows) {
    const out = page.getByTestId('out-of-document')
    await expect(out).toContainText('Your code was used twice', { timeout: HEARD_MS })
    await expect(out).toContainText('then ask Ana for a new code.')
    await expect(out.getByRole('button', { name: 'Copy the text' })).toBeVisible()
  }
  await expect(bens.page.getByTestId('text')).toContainText('Hello world from Ben')
  expect(await again.paragraphs()).toEqual(['Hello world'])
  const share = await openShare(again.window.page)
  await expect(share.getByRole('listitem').filter({ hasText: 'Ben' })).toContainText('code used twice, nobody got in')
  await expect(share).toContainText('One of them may not be Ben’s, so claudia let neither in. Ask Ben about it, then make a new code.')
  await expect(share.getByRole('button', { name: 'New code for Ben…' })).toBeVisible()
})

test('Ben may only look', async ({ devices, openWindow }) => {
  const { ana, anas } = await anaWithThesis(devices, openWindow)
  const code = await invite(anas.window.page, 'Ben', 'only look')
  const ben = makeScenarioDevice(devices)
  await ben.start()
  await ana.connectTo(ben, anas.doc)
  const window = await openWindow(ben)
  await openWithCode(window, 'Ben', code)
  await waitForText(window)
  const { page } = window
  await expect(page.getByTestId('text')).toContainText('Hello world', { timeout: SHOW_MS })
  await page.getByTestId('text').click()
  await page.keyboard.type('No')
  await anas.window.page.getByTestId('text').click()
  await anas.press('End')
  await anas.type('!')
  await expect(page.getByTestId('text')).toContainText('Hello world!', { timeout: HEARD_MS })
  await expect(page.getByTestId('text')).not.toContainText('No')
  await expect(page.getByTestId('viewer-note')).toHaveText('History and chat are for the document\'s editors.')
})
