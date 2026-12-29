// The places on the front page (E18.14, mock 5), as the tests of two devices look at them.
import type { Locator, Page } from '@playwright/test'
import { expect } from './fixtures.js'
import type { HarnessDevice, HarnessDevices } from './devices.js'
import { ComposesWindow, IDLE_PASSED_MS, keptParagraphs, makeScenarioDevice } from './composes-window.js'
import type { HarnessWindow } from './fixtures.js'
import { allAreUsers, comeIn, inviteTo } from './inviting.js'

/** How long a place may take to be shown as it is: longer than a dialler waits after it was refused. */
export const PLACE_MS = 45_000

/** Ana's laptop and Ben's, places of each other, with "Thesis" on both, of which both are users, and nothing left to read about it. */
export interface TwoPlaces {
  ana: HarnessDevice
  ben: HarnessDevice
  /** Ana's window on "Thesis", which reads "Hello world". */
  anas: ComposesWindow
}

export async function twoPlaces(devices: HarnessDevices, openWindow: (device: HarnessDevice) => Promise<HarnessWindow>): Promise<TwoPlaces> {
  const [ana, ben] = [makeScenarioDevice(devices), makeScenarioDevice(devices)]
  await ana.isCalled('Ana’s laptop')
  await ben.isCalled('Ben’s laptop')
  await Promise.all([ana.start(), ben.start()])
  const anas = await ComposesWindow.create(await openWindow(ana), 'Thesis', "Ana's window")
  await anas.write('Hello world')
  await expect.poll(() => keptParagraphs(ana, anas.doc), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  const code = await inviteTo(ana, anas.doc, ben.author)
  await ana.connectTo(ben, anas.doc)
  await comeIn(ben, anas.doc, code)
  await allAreUsers([ana, ben], anas.doc)
  await expect.poll(() => keptParagraphs(ben, anas.doc).catch(() => []), { timeout: IDLE_PASSED_MS }).toEqual(['Hello world'])
  return { ana, ben, anas }
}

/** The front page of `device`, open in `window`. */
export async function frontPage(window: HarnessWindow): Promise<Page> {
  await window.page.goto(`${window.device.url}/`)
  await expect(window.page.getByTestId('this-place').getByRole('button', { name: 'Rename this device…' })).toBeVisible()
  return window.page
}

/** The place called `name` in the list "Other places". */
export function placeCalled(page: Page, name: string): Locator {
  return page.getByRole('region', { name: 'Other places' }).getByTestId('place').filter({ has: page.getByText(name, { exact: true }) })
}

/** The documents listed as those of the place shown. */
export function documentsShown(page: Page): Locator {
  return page.getByTestId('server-documents').locator('li .name')
}

/** Removes the place called `name`, as its person does on the front page. */
export async function removePlace(page: Page, name: string): Promise<void> {
  await page.getByRole('button', { name: `Name and address of ${name}…` }).click()
  await page.getByRole('dialog', { name, exact: true }).getByRole('button', { name: 'Remove this place…' }).click()
  const asks = page.getByRole('dialog', { name: `Remove ${name}?` })
  await asks.getByRole('button', { name: 'Remove', exact: true }).click()
  await expect(asks).toBeHidden()
}
