// E18.14, rule "Devices I have met are my places" (doc/specs/e18-14/sharing.feature), one test per scenario. Until a document can
// be opened with a one-time code (Taiga #1214), Ana signs in on both laptops: Ben's is a second one of hers there.
import { expect, test } from '../harness/fixtures.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, textReads } from '../harness/composes-window.js'
import { PLACE_MS, documentsShown, frontPage, placeCalled, twoPlaces } from '../harness/places.js'

test('[must not break: E18.14] What Ben writes reaches Ana by itself', async ({ devices, openWindow }) => {
  const { ana, ben, anas } = await twoPlaces(devices, openWindow)
  const { doc } = anas
  await anas.close()
  await Promise.all([ana.stop(), ben.stop()])
  await Promise.all([ana.start(), ben.start()])
  const [there, here] = [await ComposesWindow.open(await openWindow(ana), doc, "Ana's window"), await ComposesWindow.open(await openWindow(ben), doc, "Ben's window")]
  await here.press('Control+End')
  await here.press('Enter')
  await here.type('Hello Ana')
  await textReads(ana, [there, here], ['Hello world', 'Hello Ana'])
  await expect(placeCalled(await frontPage(await openWindow(ana)), 'Ben’s laptop')).toContainText('online', { timeout: PLACE_MS })
  await expect(placeCalled(await frontPage(await openWindow(ben)), 'Ana’s laptop')).toContainText('online', { timeout: PLACE_MS })
})

test('A new document always asks', async ({ devices, openWindow }) => {
  const { ana, ben } = await twoPlaces(devices, openWindow)
  const bens = await frontPage(await openWindow(ben))
  const budget = await ComposesWindow.create(await openWindow(ana), 'Budget', "Ana's window")
  const { page } = budget.window
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Manage' }).click()
  await page.getByRole('menuitem', { name: /^Send Document…/ }).click()
  const dialog = page.getByRole('dialog', { name: 'Send document' })
  await expect(dialog.getByRole('radio', { name: /^Ben’s laptop/ })).toBeChecked()
  await dialog.getByRole('button', { name: 'Send', exact: true }).click()
  const question = bens.getByTestId('offer').filter({ hasText: 'Ana’s laptop wants to send you Budget' })
  await expect(question).toBeVisible()
  await expect(question).not.toContainText('You don’t know this device yet')
  expect(ben.filesSeen()).toEqual(['Thesis.claudia'])
})

test('Neither sees what else the other has', async ({ devices, openWindow }) => {
  const { ana, ben } = await twoPlaces(devices, openWindow)
  const diary = await ComposesWindow.create(await openWindow(ana), 'Diary', "Ana's window")
  await diary.settle()
  const bens = await frontPage(await openWindow(ben))
  const anasLaptop = placeCalled(bens, 'Ana’s laptop').getByRole('button', { name: /^Ana’s laptop/ })
  await anasLaptop.focus()
  await bens.keyboard.press('Enter')
  await expect(anasLaptop).toHaveAttribute('aria-current', 'true')
  await expect(bens.getByRole('heading', { level: 1 })).toHaveText('Ana’s laptop')
  await expect(bens.getByTestId('shown-place')).toContainText('online')
  await expect(bens.getByRole('heading', { name: 'On both · 1' })).toBeVisible()
  await expect(documentsShown(bens)).toHaveText(['Thesis'])
  await expect(bens.getByText('Diary')).toHaveCount(0)
  // Nor does Ana's own page say that "Diary" is on Ben's.
  const anas = await frontPage(await openWindow(ana))
  await expect(documentsShown(anas)).toHaveCount(2)
  await placeCalled(anas, 'Ben’s laptop').getByRole('button', { name: /^Ben’s laptop/ }).click()
  await expect(documentsShown(anas)).toHaveText(['Thesis'])
  const own = anas.getByTestId('this-place').getByRole('button', { name: /^Ana’s laptop/ })
  await own.click()
  await expect(documentsShown(anas)).toHaveCount(2)
  // A collection takes the page, and this place takes it back.
  await anas.getByRole('button', { name: '+ New collection' }).click()
  await anas.getByLabel('Name of the collection').fill('Uni')
  await anas.keyboard.press('Enter')
  await anas.getByRole('button', { name: /^Uni/ }).click()
  await expect(anas.getByRole('heading', { level: 1 })).toHaveText('Uni')
  await expect(own).not.toHaveAttribute('aria-current')
  await own.click()
  await expect(documentsShown(anas)).toHaveCount(2)
})

test('Ben’s laptop comes back', async ({ devices, openWindow }) => {
  const { ana, ben, anas } = await twoPlaces(devices, openWindow)
  await anas.close()
  expect(await ben.stop()).toBe(0)
  const page = await frontPage(await openWindow(ana))
  const place = placeCalled(page, 'Ben’s laptop')
  await expect(place).toContainText('not online')
  // What both have is known also while he is away, and after Ana's claudia was started again.
  await ana.stop()
  await ana.start()
  await page.reload()
  await place.getByRole('button', { name: /^Ben’s laptop/ }).click()
  await expect(documentsShown(page)).toHaveText(['Thesis'])

  const connect = page.getByRole('button', { name: 'Connect to Ben’s laptop' })
  await connect.focus()
  await page.keyboard.press('Enter')
  await expect(place).toContainText('not reached', { timeout: SHOW_MS })
  await expect(page.getByRole('status').filter({ hasText: 'Ben’s laptop: not reached' })).toHaveCount(1)
  await expect(connect, 'the keyboard stays where it was').toBeFocused()
  await ben.start()
  await page.keyboard.press('Enter')
  await expect(place.getByText('online', { exact: true })).toBeVisible({ timeout: SHOW_MS })
  await expect(connect).toHaveCount(0)
  await expect(place.getByRole('button', { name: /^Ben’s laptop/ }), 'the keyboard is not left on what is gone').toBeFocused()
})

test('Ana gives the place a name of her own', async ({ devices, openWindow }) => {
  const { ana, ben, anas } = await twoPlaces(devices, openWindow)
  await anas.close()
  const page = await frontPage(await openWindow(ana))
  const pencil = page.getByRole('button', { name: 'Name and address of Ben’s laptop…' })
  await pencil.focus()
  await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Ben’s laptop' })
  await expect(dialog.getByLabel('Name')).toBeFocused()
  await dialog.getByLabel('Name').fill('Ben at home')
  await page.keyboard.press('Enter')
  await expect(dialog).toBeHidden()
  await expect(placeCalled(page, 'Ben at home')).toBeVisible()
  await ana.stop()
  await ana.start()
  await expect(placeCalled(await frontPage(await openWindow(ana)), 'Ben at home')).toBeVisible()

  // Ben sees his laptop's own name, and can change it: Ana's own goes before it.
  const bens = await frontPage(await openWindow(ben))
  const own = bens.getByTestId('this-place')
  await expect(own).toContainText('Ben’s laptop')
  await own.getByRole('button', { name: 'Rename this device…' }).click()
  const renaming = bens.getByRole('dialog', { name: 'This device' })
  await renaming.getByLabel('Name').fill(' ')
  await bens.keyboard.press('Enter')
  await expect(renaming.getByRole('alert')).toHaveText('A device needs a name.')
  await renaming.getByLabel('Name').fill('Ben’s desktop')
  await renaming.getByRole('button', { name: 'Save' }).click()
  await expect(own).toContainText('Ben’s desktop')
  await expect(placeCalled(page, 'Ben at home')).toBeVisible()
})

test('A different device answers', async ({ devices, openWindow }) => {
  const { ana, ben } = await twoPlaces(devices, openWindow)
  const address = ben.peerAddress ?? ''
  expect(await ben.stop()).toBe(0)
  const office = devices.make()
  await office.isCalled('Office PC')
  office.peerAddress = address
  await office.start()
  const window = await openWindow(ana)
  window.expectedErrors.push('409 (Conflict)') // the address that is refused, which a browser logs
  const page = await frontPage(window)
  const place = placeCalled(page, 'Ben’s laptop')
  await expect(place).toContainText('a different device answers', { timeout: PLACE_MS })
  await expect(place).toContainText(`“Office PC” answers at ${address}. No document is sent to it.`)
  expect(office.filesSeen()).toEqual([])

  // The link opens the window that changes the address: not to another one's either.
  await place.getByRole('button', { name: 'Change the address…' }).click()
  const dialog = page.getByRole('dialog', { name: 'Ben’s laptop' })
  const other = devices.make()
  await other.isCalled('Studio PC')
  await other.start()
  await dialog.getByLabel('Address').fill(other.peerAddress ?? '')
  await dialog.getByRole('button', { name: 'Save' }).click()
  await expect(dialog.getByRole('alert')).toHaveText(`A different device, “Studio PC”, answers at ${String(other.peerAddress)}. The address wasn’t changed.`)
  // Where Ben's is now.
  ben.peerAddress = null
  await ben.start()
  await dialog.getByLabel('Address').fill(String(ben.peerAddress))
  await dialog.getByRole('button', { name: 'Save' }).click()
  await expect(dialog).toBeHidden()
  await expect(place.getByText('online', { exact: true })).toBeVisible({ timeout: SHOW_MS })
})

test('Ana sends a document to a place, and a different device answers', async ({ devices, openWindow }) => {
  const { ben, anas } = await twoPlaces(devices, openWindow)
  const address = ben.peerAddress ?? ''
  expect(await ben.stop()).toBe(0)
  const office = devices.make()
  await office.isCalled('Office PC')
  office.peerAddress = address
  await office.start()
  const { page } = anas.window
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Manage' }).click()
  await page.getByRole('menuitem', { name: /^Send Document…/ }).click()
  const dialog = page.getByRole('dialog', { name: 'Send document' })
  await dialog.getByRole('button', { name: 'Send', exact: true }).click()
  await expect(dialog.getByTestId('send-problem')).toContainText('This isn’t the “Ben’s laptop” you know.', { timeout: SHOW_MS })
  await expect(dialog.getByTestId('send-problem')).toContainText(`A different device, “Office PC”, answers at ${address}. The document was not sent.`)
  await dialog.getByRole('button', { name: 'Change the address…' }).click()
  await expect(page.getByRole('dialog', { name: 'Ben’s laptop' }).getByLabel('Address')).toHaveValue(address)
  expect(office.filesSeen()).toEqual([])
})

test('Ana removes the place', async ({ devices, openWindow }) => {
  const { ana, ben, anas } = await twoPlaces(devices, openWindow)
  const bens = await ComposesWindow.open(await openWindow(ben), anas.doc, "Ben's window")
  const page = await frontPage(await openWindow(ana))
  await page.getByRole('button', { name: 'Name and address of Ben’s laptop…' }).click()
  await page.getByRole('dialog', { name: 'Ben’s laptop' }).getByRole('button', { name: 'Remove this place…' }).click()
  const asks = page.getByRole('dialog', { name: 'Remove Ben’s laptop?' })
  await expect(asks).toContainText('The documents you both have stay on both devices')
  await expect(asks.getByRole('button', { name: 'Cancel' })).toBeFocused()
  // Not today, but while her device looks who answers at a new address, which takes a while: nothing of that is kept.
  await page.keyboard.press('Enter')
  const pencil = page.getByRole('button', { name: 'Name and address of Ben’s laptop…' })
  await expect(pencil, 'the keyboard goes back').toBeFocused()
  await page.keyboard.press('Enter')
  const dialog = page.getByRole('dialog', { name: 'Ben’s laptop' })
  await dialog.getByLabel('Address').fill('127.0.0.1:1')
  await dialog.getByRole('button', { name: 'Remove this place…' }).click()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(asks).toBeHidden()
  await expect(page.getByTestId('other-places')).toHaveCount(0)
  await expect(page.getByTestId('this-place').getByRole('button', { name: /^Ana’s laptop/ }), 'the keyboard is not left on what is gone').toBeFocused()

  await expect.poll(() => bens.indicator(), { timeout: SHOW_MS }).toContain('Not connected')
  await bens.press('Control+End')
  await bens.type('!')
  // On a branch of his own, as whatever is written while no other device is there (D3120).
  await expect.poll(() => bens.paragraphs(), { timeout: SHOW_MS }).toEqual(['Hello world!'])
  await page.waitForTimeout(IDLE_PASSED_MS - SHOW_MS + 1500)
  expect(await anas.paragraphs()).toEqual(['Hello world'])
  expect([ana.filesSeen(), ben.filesSeen()]).toEqual([['Thesis.claudia'], ['Thesis.claudia']])
  // Ben is told no more than that hers is not online.
  await expect(placeCalled(await frontPage(await openWindow(ben)), 'Ana’s laptop')).toContainText('not online')
})
