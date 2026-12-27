// E18.14, the rules "A document opens only for its users" and "What someone may do is what I chose"
// (doc/specs/e18-14/sharing.feature, Taiga #1215), as far as one user goes: inviting others comes with Taiga #1214.
import { expect, test as base, type HarnessWindow } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, SHOW_MS, startScenarioDevice, textReads, waitForText } from '../harness/composes-window.js'
import { fillInDocumentForm, fillInUser } from '../harness/signing-in.js'

const NOT_RIGHT = 'The name or password is not right.'

/** Ana's device, on which she created the text "Thesis" and typed "Hello world", her window closed; and a new window. */
const test = base.extend<{ device: HarnessDevice; front: HarnessWindow }>({
  device: async ({ devices, openWindow }, use) => {
    const device = await startScenarioDevice(devices)
    const ana = await ComposesWindow.create(await openWindow(device), 'Thesis')
    await ana.type('Hello world')
    await textReads(device, [ana], ['Hello world'])
    await ana.close()
    await use(device)
  },
  front: async ({ device, openWindow }, use) => {
    const window = await openWindow(device)
    await window.page.goto(`${device.url}/`)
    await use(window)
  },
})

/** Fills in the form of the front page, and presses Open. */
async function open({ page }: HarnessWindow, user: string, password?: string): Promise<void> {
  await fillInDocumentForm(page, 'Thesis', user, password)
  await page.getByRole('button', { name: 'Open', exact: true }).click()
}

test('[must not break: E18.14] Ana opens her own document, also after claudia was started again', async ({ device, front }) => {
  await open(front, 'Ana')
  await waitForText(front)
  await expect(front.page.getByTestId('text')).toContainText('Hello world', { timeout: SHOW_MS })
  await front.page.goto('about:blank')
  expect(await device.stop()).toBe(0)
  await device.start()
  await front.page.goto(`${device.url}/`)
  // The page fills in the document she had open last.
  await fillInUser(front.page, 'Ana')
  await front.page.getByRole('button', { name: 'Open', exact: true }).click()
  await waitForText(front)
  await expect(front.page.getByTestId('text')).toContainText('Hello world', { timeout: SHOW_MS })
})

test("[must not break: E18.14] A wrong password doesn't open it, and a wrong name looks the same", async ({ device, front }) => {
  // While Ana is signed in, and after a restart, when nobody is.
  for (const restarted of [false, true]) {
    if (restarted) {
      expect(await device.stop()).toBe(0)
      await device.start()
      await front.page.goto(`${device.url}/`)
    }
    for (const [user, password] of [['Ana', 'Thesis-2028'], ['Carla', undefined]] as const) {
      await open(front, user, password)
      await expect(front.page.getByRole('alert')).toHaveText(NOT_RIGHT, { timeout: SHOW_MS })
      await expect(front.page.getByTestId('text')).toHaveCount(0)
    }
  }
})

test('A password that is easy to guess creates nothing, and claudia says what it needs', async ({ device, front: { page } }) => {
  await fillInDocumentForm(page, 'Budget', 'Ana', 'budget')
  await page.getByRole('button', { name: 'Create document' }).click()
  await expect(page.getByRole('alert')).toHaveText('Choose a password of at least 8 characters, with a capital letter, a small letter and a digit.')
  expect(device.filesSeen()).toEqual(['Thesis.claudia'])
})

test('Nothing on the front page offers a way back in that is not there yet', async ({ front: { page } }) => {
  await expect(page.locator('input[name=password]')).toBeVisible()
  await expect(page.getByRole('button', { name: 'I forgot my password' })).toHaveCount(0)
})

test('The Share window is honest', async ({ front }) => {
  await open(front, 'Ana')
  await waitForText(front)
  await front.page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await front.page.getByRole('menuitem', { name: 'Manage' }).click()
  await front.page.getByRole('menuitem', { name: /^Share/ }).click()
  const share = front.page.getByRole('dialog', { name: 'Share this document' })
  await expect(share.getByTestId('not-encrypted')).toContainText('The file itself isn’t encrypted yet.')
  await expect(share.getByRole('listitem')).toHaveText(['Ana · youowner'])
  await expect(share.getByRole('button')).toHaveText(['Done'])
  await share.getByRole('button', { name: 'Done' }).click()
  await expect(share).toHaveCount(0)
})
