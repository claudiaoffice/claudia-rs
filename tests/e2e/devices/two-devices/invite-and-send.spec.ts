// E18.14, rule "I invite and send in one go" (doc/specs/e18-14/sharing.feature, Taiga #1218), in the windows of both: from the
// Share window to both writing in the document.
import type { Locator, Page } from '@playwright/test'
import { expect, test } from '../harness/fixtures.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, makeScenarioDevice, waitForText } from '../harness/composes-window.js'
import { openShare } from '../harness/inviting.js'
import { twoPlaces } from '../harness/places.js'
import { PASSWORD } from '../harness/signing-in.js'

// A name with a password or a code is tried for about half a second on purpose (D3192), longer in a debug build.
test.describe.configure({ timeout: 180_000 })

/** How long the document may take to be on the other device, and news to be in the other's windows. */
const ARRIVES_MS = 15_000

/** Ana invites Ben in her window, and goes on to send him the document: the Send window, and his code. */
async function inviteAndGoOn(page: Page): Promise<{ send: Locator; code: string }> {
  const share = await openShare(page)
  await share.getByLabel('Name').fill('Ben')
  await share.getByRole('button', { name: 'Invite', exact: true }).click()
  const invited = page.getByRole('dialog', { name: 'Ben is invited' })
  const code = await invited.getByTestId('one-time-code').innerText()
  await expect(invited).toContainText('Ben also needs the document itself.')
  await invited.getByRole('button', { name: 'Send it to a device…' }).click()
  const send = page.getByRole('dialog', { name: 'Send document' })
  await expect(send.getByTestId('one-time-code')).toHaveText(code)
  return { send, code }
}

/** Ben accepts `name` in `page`, and presses Open… once it is there: the form asks for his code. */
async function acceptAndOpen(page: Page, name: string) {
  const offer = page.getByTestId('offer').filter({ hasText: name })
  await offer.getByRole('button', { name: 'Accept' }).click()
  await offer.getByRole('button', { name: 'Open…' }).click({ timeout: ARRIVES_MS })
  await expect(page.locator('input[name=document]')).toHaveValue(name)
  await expect(page.getByLabel('One-time code')).toBeVisible()
}

/** Ben fills in the code and the password he chooses, and opens the document. */
async function openWith(page: Page, code: string) {
  await page.getByLabel('One-time code').fill(code)
  await page.locator('input[name=password]').fill(PASSWORD)
  await page.getByRole('button', { name: 'Open', exact: true }).click()
}

test('[must not break: E18.14] Ana does it all from the Share window', async ({ devices, openWindow }) => {
  const [ana, ben] = [makeScenarioDevice(devices), makeScenarioDevice(devices)]
  await ana.isCalled('Ana’s laptop')
  await ben.isCalled('Ben’s laptop')
  await Promise.all([ana.start(), ben.start()])
  const anas = await ComposesWindow.create(await openWindow(ana), 'Thesis', "Ana's window")
  await anas.write('Hello world')
  await expect.poll(() => keptParagraphs(ana, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  const bens = await openWindow(ben)
  await bens.page.goto(`${ben.url}/`)

  const { send, code } = await inviteAndGoOn(anas.window.page)
  await expect(send.getByLabel('Address')).toBeFocused()
  await send.getByLabel('Address').fill((await bens.page.getByTestId('own-address').textContent()) ?? '')
  await send.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(send.getByTestId('send-waits')).toHaveText('Waiting for Ben’s laptop to accept…')
  await expect(send.getByTestId('one-time-code'), 'Ben may need it only now').toHaveText(code)

  await acceptAndOpen(bens.page, 'Thesis')
  await expect(bens.page.locator('input[name=user]'), 'his name is asked first').toBeFocused()
  await bens.page.keyboard.type('Ben')
  await openWith(bens.page, code)
  await waitForText(bens)
  await expect(send.getByTestId('send-accepted')).toContainText('Ben’s laptop has accepted “Thesis”.')
  await send.getByRole('button', { name: 'Done' }).click()
  await expect(anas.window.page.getByRole('dialog'), 'she goes on writing').toHaveCount(0)

  // Both write in it.
  const bensText = bens.page.getByTestId('text')
  await expect(bensText).toContainText('Hello world', { timeout: SHOW_MS })
  await bensText.click()
  await bens.page.keyboard.press('Control+End')
  await bens.page.keyboard.type(' from Ben')
  await expect.poll(() => anas.paragraphs(), { timeout: ARRIVES_MS }).toEqual(['Hello world from Ben'])
  await expect.poll(() => keptParagraphs(ana, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world from Ben'])
  await anas.window.page.getByTestId('text').click()
  await expect(anas.window.page.locator('.theirs-held'), 'Ben’s hold on the end of the text is over').toHaveCount(0, { timeout: ARRIVES_MS })
  await anas.press('Control+End')
  await anas.type(' and Ana')
  await expect(bensText).toContainText('Hello world from Ben and Ana', { timeout: ARRIVES_MS })
})

test('Ana chooses his place, and has his code until she is done', async ({ devices, openWindow }) => {
  const { ana, ben, anas } = await twoPlaces(devices, openWindow)
  const bens = await ComposesWindow.open(await openWindow(ben), anas.doc, "Ben's window")
  const diary = await ComposesWindow.create(await openWindow(ana), 'Diary', "Ana's second window")
  const { page } = diary.window

  // "Not now" leads back to the list, which has a new code for him.
  const first = await inviteAndGoOn(page)
  await first.send.getByRole('button', { name: 'Not now' }).click()
  const share = page.getByRole('dialog', { name: 'Share this document' })
  await share.getByRole('button', { name: 'New code for Ben…' }).click()
  await page.getByRole('dialog', { name: 'Make a new code for Ben?' }).getByRole('button', { name: 'Make a new code' }).click()
  const again = page.getByRole('dialog', { name: 'A new code for Ben' })
  await expect(again.getByRole('button', { name: 'Send it to a device…' })).toHaveCount(0)
  await again.getByRole('button', { name: 'Done' }).click()
  await share.getByLabel('Name').fill('Benjamin')
  await share.getByRole('button', { name: 'Invite', exact: true }).click()
  const invited = page.getByRole('dialog', { name: 'Benjamin is invited' })
  const code = await invited.getByTestId('one-time-code').innerText()
  await invited.getByRole('button', { name: 'Send it to a device…' }).click()

  // Taking it back leaves her with the code, to send it anew.
  const send = page.getByRole('dialog', { name: 'Send document' })
  const place = send.getByRole('radio', { name: /^Ben’s laptop.*online$/ })
  await expect(place).toBeChecked()
  await send.getByRole('button', { name: 'Send', exact: true }).click()
  await send.getByRole('button', { name: 'Don’t send' }).click()
  await expect(place).toBeFocused()
  await expect(send.getByTestId('one-time-code')).toHaveText(code)
  await bens.window.page.getByTestId('offer').filter({ hasText: 'is no longer sending Diary' }).getByRole('button', { name: 'Close' }).click()
  await send.getByRole('button', { name: 'Send', exact: true }).click()

  // Ben is in another document: "Open…" leads him from there to the form for his code.
  await acceptAndOpen(bens.window.page, 'Diary')
  await expect(bens.window.page.getByLabel('One-time code')).toBeFocused()
  await bens.window.page.locator('input[name=user]').fill('Benjamin')
  await openWith(bens.window.page, code)
  await expect(bens.window.page.getByTestId('text')).toBeVisible({ timeout: 60_000 })
})
