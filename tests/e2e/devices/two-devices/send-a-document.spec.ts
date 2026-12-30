// E18.14, rule "I send a document to another device, and its person decides" (doc/specs/e18-14/sharing.feature), one test
// per scenario. Ana's laptop and Ben's have never met; Ana has "Thesis" open, which reads "Hello world".
import type { Page } from '@playwright/test'
import { expect, test, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice, HarnessDevices } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, makeScenarioDevice } from '../harness/composes-window.js'
import { unlock } from '../harness/scripted-window.js'

/** How long the document may take to be on the other device: far more than on any network at home. */
const ARRIVES_MS = 15_000

interface Two {
  ana: HarnessDevice
  ben: HarnessDevice
  /** Ana's window on "Thesis". */
  anas: ComposesWindow
  /** Ben's front page, and the address he reads there. */
  bens: Page
  address: string
}

async function anaAndBen(devices: HarnessDevices, openWindow: (device: HarnessDevice) => Promise<HarnessWindow>): Promise<Two> {
  const [ana, ben] = [makeScenarioDevice(devices), makeScenarioDevice(devices)]
  await ana.isCalled('Ana’s laptop')
  await ben.isCalled('Ben’s laptop')
  await Promise.all([ana.start(), ben.start()])
  const anas = await ComposesWindow.create(await openWindow(ana), 'Thesis', "Ana's window")
  await anas.write('Hello world')
  await expect.poll(() => keptParagraphs(ana, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  const { page: bens } = await openWindow(ben)
  await bens.goto(`${ben.url}/`)
  await expect(bens.getByTestId('this-place')).toContainText('Ben’s laptop')
  const address = (await bens.getByTestId('own-address').textContent()) ?? ''
  expect(address).toBe(ben.peerAddress)
  return { ana, ben, anas, bens, address }
}

/** Ana's window File ▸ Manage ▸ Send Document…, opened from the menu. */
async function sendDocument(anas: ComposesWindow) {
  const { page } = anas.window
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Manage' }).click()
  await page.getByRole('menuitem', { name: /^Send Document…/ }).click()
  return page.getByRole('dialog', { name: 'Send document' })
}

/** Ana sends "Thesis" to `address`: her window, which waits. */
async function anaSends(anas: ComposesWindow, address: string) {
  const dialog = await sendDocument(anas)
  await expect(dialog.getByLabel('Address')).toBeFocused()
  await dialog.getByLabel('Address').fill(address)
  await dialog.getByRole('button', { name: 'Send', exact: true }).click()
  return dialog
}

const question = (page: Page) => page.getByTestId('offer').filter({ hasText: 'Ana’s laptop wants to send you Thesis' })

test('[must not break: E18.14] Ben accepts', async ({ devices, openWindow }) => {
  const { ana, ben, anas, bens, address } = await anaAndBen(devices, openWindow)
  const dialog = await anaSends(anas, address)
  await expect(dialog.getByTestId('send-waits')).toHaveText('Waiting for Ben’s laptop to accept…')
  await expect(question(bens)).toContainText('If you accept, it becomes one of your places, and Ben’s laptop one of its places.')
  await question(bens).getByRole('button', { name: 'Accept' }).click()

  await expect(dialog.getByTestId('send-accepted')).toContainText('Ben’s laptop has accepted “Thesis”.')
  await expect(dialog.getByRole('button', { name: 'Done' }), 'the keyboard is not left on what is gone').toBeFocused()
  await anas.window.page.keyboard.press('Enter')
  await expect(dialog).toBeHidden()
  await expect(anas.window.page.getByTestId('answer'), 'read already').toHaveCount(0)

  const arrived = bens.getByTestId('offer').filter({ hasText: 'Thesis is on Ben’s laptop now.' })
  await expect(arrived).toBeVisible({ timeout: ARRIVES_MS })
  expect(ben.filesSeen()).toEqual(['Thesis.claudia'])
  // Nobody is invited: only Ana can read it, on Ben's device too.
  await unlock(ben, anas.doc, ana.author)
  expect(await ben.fingerprint(anas.doc)).toMatchObject({ main: (await ana.fingerprint(anas.doc)).main })
  await arrived.getByRole('button', { name: 'Open…' }).click()
  await expect(bens.locator('input[name=document]')).toHaveValue('Thesis')
  await expect(arrived).toHaveCount(0)
  // What Ana writes from now on reaches Ben's device by itself.
  await anas.window.page.getByTestId('text').click()
  await anas.press('End')
  await anas.type('!')
  await expect.poll(() => keptParagraphs(ben, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world!'])
  // The next time, his laptop is there to be chosen.
  const again = await sendDocument(anas)
  const place = again.getByRole('radio', { name: /^Ben’s laptop.*online$/ })
  await expect(place).toBeChecked()
  await expect(place).toBeFocused()
  await again.press('Escape')
  await expect(again).toBeHidden()
})

test('Ben declines', async ({ devices, openWindow }) => {
  const { ben, anas, bens, address } = await anaAndBen(devices, openWindow)
  const dialog = await anaSends(anas, address)
  await question(bens).getByRole('button', { name: 'Decline' }).click()
  await expect(dialog.getByTestId('send-declined')).toContainText('Ben’s laptop has declined “Thesis”.')
  await expect(question(bens)).toHaveCount(0)
  expect(ben.filesSeen()).toEqual([])
  // Neither is a place of the other: Ana is asked for an address again.
  await dialog.getByRole('button', { name: 'Close' }).click()
  const again = await sendDocument(anas)
  await expect(again.getByLabel('Address')).toBeVisible()
  await expect(again.getByRole('radio')).toHaveCount(0)
})

test('Nobody is there', async ({ devices, openWindow }) => {
  const { ben, anas, address } = await anaAndBen(devices, openWindow)
  expect(await ben.stop()).toBe(0)
  const dialog = await anaSends(anas, address)
  await expect(dialog.getByTestId('send-problem')).toContainText(`No claudia can be reached at ${address}.`)
  // An IPv6 address, of this computer, where nothing listens.
  await dialog.getByLabel('Address').fill('[::1]:1')
  await dialog.getByRole('button', { name: 'Try again' }).click()
  await expect(dialog.getByTestId('send-problem')).toContainText('No claudia can be reached at [::1]:1.')
  await expect(dialog.getByTestId('send-problem')).toContainText('This is an IPv6 address, and claudia uses IPv4 addresses')
  // Once he is back, she tries again from the same window.
  await ben.start()
  await dialog.getByLabel('Address').fill(address)
  await dialog.getByRole('button', { name: 'Try again' }).click()
  await expect(dialog.getByTestId('send-waits')).toHaveText('Waiting for Ben’s laptop to accept…')
})

test('Ana takes it back', async ({ devices, openWindow }) => {
  const { anas, bens, address } = await anaAndBen(devices, openWindow)
  const dialog = await anaSends(anas, address)
  await expect(question(bens)).toBeVisible()
  await dialog.getByRole('button', { name: 'Don’t send' }).click()
  await expect(dialog).toBeHidden()
  const withdrawn = bens.getByTestId('offer').filter({ hasText: 'Ana’s laptop is no longer sending Thesis.' })
  await expect(withdrawn).toBeVisible()
  await expect(bens.getByRole('button', { name: 'Accept' })).toHaveCount(0)
  await withdrawn.getByRole('button', { name: 'Close' }).click()
  await expect(bens.getByTestId('offer')).toHaveCount(0)
})

test('The question shows in every window', async ({ devices, openWindow }) => {
  const { ben, anas, address } = await anaAndBen(devices, openWindow)
  const letter = await ComposesWindow.create(await openWindow(ben), 'Letter', "Ben's first window")
  const list = await ComposesWindow.create(await openWindow(ben), 'List', "Ben's second window")
  // Ana goes on writing, and is told by a notice.
  await (await anaSends(anas, address)).getByRole('button', { name: 'Close' }).click()
  await expect(question(letter.window.page)).toBeVisible()
  await expect(question(list.window.page)).toBeVisible()
  // It takes no focus: what Ben types meanwhile goes into his text.
  await letter.type('Dear')
  await expect.poll(() => letter.paragraphs(), { timeout: SHOW_MS }).toEqual(['Dear'])
  await question(letter.window.page).getByRole('button', { name: 'Accept' }).click()
  await expect(question(list.window.page)).toHaveCount(0)
  await expect(anas.window.page.getByTestId('answer')).toContainText('Ben’s laptop has accepted “Thesis”.')
})
