// doc/specs/e18-10/word-export.feature in the window (Taiga #1235): what the export dialog says, and the file that the browser
// saves. What is in a file of any text is tested in Rust, and with LibreOffice (`crates/claudia-composes-office/tests`).
import { test as base, expect } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, makeScenarioDevice, startScenarioDevice } from '../harness/composes-window.js'
import { DeviceSocket, ExportDialog, onDisk, partsOf, wordParagraphs, type ToldLoss } from '../harness/export-dialog.js'
import { ImportDialog } from '../harness/import-dialog.js'
import { allAreUsers, comeIn, inviteTo } from '../harness/inviting.js'

const REPORT = ['Dear Ben,', 'Meet me at noon.']
const STAYS = 'This saves the text of Report as it is now. The history, the chat and who wrote what stay in claudia.'
const COMMENTS: ToldLoss = { kind: 'comment', effect: 'gone', count: 2, details: [] }
const LINKS: ToldLoss = { kind: 'link', effect: 'changed', count: 3, details: [] }

/** Ana's window on "Report", with the background's two paragraphs, and what stands between it and her device. */
interface Desk {
  ana: HarnessDevice
  report: ComposesWindow
  between: DeviceSocket
}

const test = base.extend<{ desk: Desk }>({
  desk: async ({ devices, openWindow }, use) => {
    const ana = await startScenarioDevice(devices)
    const window = await openWindow(ana)
    const between = await DeviceSocket.of(window.page)
    const report = await ComposesWindow.create(window, 'Report', 'Ana\'s window')
    await report.write(...REPORT)
    await use({ ana, report, between })
  },
})

test('[must not break: E18.10] Ana exports a text to Word, and Ben sends it back unchanged', async ({ desk: { ana, report, between }, openWindow }) => {
  const exporting = await ExportDialog.on(report)
  await expect(exporting.dialog.getByText(STAYS)).toBeVisible()
  await expect(exporting.dialog.getByLabel('Save as').getByRole('option')).toHaveText(['Word (.docx)', 'Markdown (.md)'])
  const file = await exporting.saves()
  expect([file.name, wordParagraphs(file)]).toEqual(['Report.docx', REPORT])
  await expect(exporting.dialog.getByRole('status')).toContainText('Saved.')
  await expect(exporting.dialog.getByRole('status')).toContainText('Everything in the text is in the file.')
  await expect(exporting.dialog.getByText(/^Word · \d+ kB$/)).toBeVisible()
  await expect.poll(() => between.asked.slice(-2)).toEqual(['export_office', 'cancel_export'])
  await exporting.button('Done').click()
  await expect(exporting.dialog).toBeHidden()
  expect(await report.paragraphs()).toEqual(REPORT)

  const importing = await ImportDialog.on(await openWindow(ana))
  await importing.pick(file)
  await expect(importing.dialog.getByText('Everything in this file comes along.')).toBeVisible()
  await importing.fillIn()
  const back = await ComposesWindow.openedBy(importing.window, () => importing.button('Import').click())
  expect(await back.paragraphs()).toEqual(REPORT)
})

test('[must not break: E18.10] The words Ana typed just now', async ({ desk: { report, between } }) => {
  between.slowEdits = 150
  await report.caretAfter('noon.')
  await report.type(' Bring')
  await report.press('Enter')
  await report.type('bread.')
  const exporting = await ExportDialog.withKeys(report)
  const file = await exporting.saves()
  expect(wordParagraphs(file)).toEqual(['Dear Ben,', 'Meet me at noon. Bring', 'bread.'])
  // They were still queued: edits went out after Export was pressed, and the export only after the last of them.
  expect(between.asked.lastIndexOf('replace_text')).toBeLessThan(between.asked.indexOf('export_office'))
})

test('Words that are easily damaged, and none that Ana deleted', async ({ desk: { report } }) => {
  const words = ['Grüße, Žofie, 你好', '🙂 👩‍👩‍👧', 'a < b & c > d', 'two  spaces']
  const { keyboard } = report.window.page
  await report.type(' Late.')
  await report.settle()
  await report.press('Backspace', ' Late.'.length)
  for (const each of words) {
    await report.press('Enter')
    await keyboard.insertText(each)
  }
  const file = await (await ExportDialog.on(report)).saves()
  expect(wordParagraphs(file)).toEqual([...REPORT, ...words])
  for (const [name, part] of partsOf(file)) expect(part, name).not.toMatch(/Late|Ana/)
})

test('An empty text', async ({ desk: { ana }, openWindow }) => {
  const empty = await ComposesWindow.create(await openWindow(ana), 'Nothing')
  const file = await (await ExportDialog.on(empty)).saves()
  expect([file.name, wordParagraphs(file)]).toEqual(['Nothing.docx', ['']])
})

test('Ana saves the file all the same, although it can\'t hold something', async ({ desk: { report, between } }) => {
  between.losses = [COMMENTS, LINKS]
  const exporting = await ExportDialog.on(report)
  await exporting.button('Export').click()
  await expect(exporting.dialog.getByRole('heading', { level: 3 })).toHaveText(['Won’t be in the file', 'Will be changed in the file'])
  expect(await exporting.listOf('Won’t be in the file')).toEqual(['Comments (2) | They won’t be in the file.'])
  expect(await exporting.listOf('Will be changed in the file')).toEqual(['Links (3) | They will be in the file in another form.'])
  await expect(exporting.dialog.getByText('Word · not saved yet')).toBeVisible()
  expect(exporting.downloads).toEqual([])
  expect(wordParagraphs(await exporting.saves('Save'))).toEqual(REPORT)
  await expect(exporting.dialog.getByRole('status')).toHaveText('Saved.')
})

test('Ana cancels, or picks another format', async ({ desk: { report, between } }) => {
  between.losses = [COMMENTS]
  let exporting = await ExportDialog.on(report)
  await exporting.button('Export').click()
  await exporting.button('Other format…').click()
  await expect(exporting.dialog.getByLabel('Save as')).toBeFocused()
  await expect.poll(() => between.asked.at(-1)).toBe('cancel_export')
  await exporting.button('Export').click()
  await exporting.button('Cancel').click()
  await expect(exporting.dialog).toBeHidden()
  await expect.poll(() => between.asked.filter((method) => method.endsWith('_export') || method === 'export_office')).toEqual(['export_office', 'cancel_export', 'export_office', 'cancel_export'])
  expect(exporting.downloads).toEqual([])

  exporting = await ExportDialog.on(report)
  await exporting.dialog.getByLabel('Save as').selectOption({ label: 'Markdown (.md)' })
  const file = await exporting.saves()
  expect([file.name, file.buffer.toString('utf8').trim()]).toEqual(['Report.md', REPORT.join('\n\n')])
  await expect(exporting.dialog.getByRole('status')).toHaveText('Saved.')
})

test('A file that claudia has forgotten is made again, and Ana reads what is new in the list', async ({ desk: { report, between } }) => {
  // The browser logs each 404, whatever the page makes of it.
  report.window.expectedErrors.push('404', '/api/exports')
  between.losses = [COMMENTS]
  const exporting = await ExportDialog.on(report)
  await exporting.button('Export').click()
  await expect(exporting.button('Save')).toBeVisible()
  between.forgetsTheFile()
  between.losses = [COMMENTS, LINKS]
  await exporting.button('Save').click()
  await expect(exporting.dialog.getByRole('alert')).toHaveText('The document has changed since you pressed Export. Read again what won’t be in the file, then press Save.')
  expect(await exporting.listOf('Will be changed in the file')).toHaveLength(1)
  await expect(exporting.dialog.getByRole('group')).toBeFocused()
  expect(exporting.downloads).toEqual([])
  between.forgetsTheFile()
  expect(wordParagraphs(await exporting.saves('Save'))).toEqual(REPORT)
})

test('The keyboard is still in the dialog when a file made again can\'t be fetched', async ({ desk: { report, between } }) => {
  report.window.expectedErrors.push('404', '500', '/api/exports')
  between.losses = [COMMENTS]
  const exporting = await ExportDialog.on(report)
  await exporting.button('Export').click()
  await expect(exporting.button('Save')).toBeVisible()
  between.forgetsTheFile()
  between.losses = []
  let fetched = 0
  await report.window.page.route('**/api/exports', (route) => (++fetched === 1 ? route.continue() : route.fulfill({ status: 500 })))
  await exporting.button('Save').click()
  await expect(exporting.dialog.getByRole('alert')).toContainText('the file wasn’t saved')
  await expect(exporting.dialog.getByLabel('Save as')).toBeFocused()
})

test('A name that a file can\'t have', async ({ desk: { ana }, openWindow }) => {
  const costs = await ComposesWindow.create(await openWindow(ana), 'Costs 1/2: draft?')
  await costs.write('One.')
  const file = await (await ExportDialog.on(costs)).saves()
  expect([file.name, wordParagraphs(file)]).toEqual(['Costs 1-2- draft-.docx', ['One.']])
  expect(ana.filesSeen()).toContain('Costs 1-2- draft-.claudia')
})

test('The file can\'t be made while the device is gone, and then it can', async ({ desk: { ana, report } }) => {
  await expect.poll(() => keptParagraphs(ana, report.doc), { timeout: IDLE_PASSED_MS }).toEqual(REPORT)
  const exporting = await ExportDialog.on(report)
  report.window.expectedErrors.push('ERR_CONNECTION_REFUSED', '/ws')
  await ana.stop()
  await exporting.button('Export').click()
  await expect(exporting.dialog.getByRole('alert')).toHaveText('Something went wrong, and the file wasn’t saved. Try again.')
  await expect(exporting.button('Export')).toBeFocused()
  await ana.start()
  await expect.poll(() => report.bar(), { timeout: 3 * SHOW_MS }).toBe('')
  expect(wordParagraphs(await exporting.saves())).toEqual(REPORT)
})

test('The export with the keyboard alone', async ({ desk: { report, between } }) => {
  const { keyboard } = report.window.page
  between.losses = [COMMENTS]
  const exporting = await ExportDialog.withKeys(report)
  await expect(exporting.dialog.getByLabel('Save as')).toBeFocused()
  await keyboard.press('Tab')
  await expect(exporting.button('Export')).toBeFocused()
  await keyboard.press('Enter')
  // Pressed twice, Enter saves nothing: the list has the focus, and is read out.
  const list = exporting.dialog.getByRole('group', { name: 'Report.docx' })
  await expect(list).toBeFocused()
  await keyboard.press('Enter')
  await expect(list).toHaveAccessibleDescription(/Won’t be in the file Comments \(2\).*Everything else is in the file\./)
  expect(exporting.downloads).toEqual([])
  await keyboard.press('Tab')
  await expect(exporting.button('Save')).toBeFocused()
  await expect(exporting.button('Save')).toHaveAccessibleDescription(/Comments \(2\)/)
  const saving = report.window.page.waitForEvent('download')
  await keyboard.press('Enter')
  expect((await onDisk(await saving)).name).toBe('Report.docx')
  await expect(exporting.button('Done')).toBeFocused()
  await keyboard.press('Enter')
  await expect(exporting.dialog).toBeHidden()

  const again = await ExportDialog.withKeys(report)
  await expect(again.dialog).toBeVisible()
  await keyboard.press('Escape')
  await expect(again.dialog).toBeHidden()
})

test('Carla may only look', async ({ desk: { ana, report }, devices, openWindow }) => {
  await expect.poll(() => keptParagraphs(ana, report.doc), { timeout: IDLE_PASSED_MS }).toEqual(REPORT)
  const carla = makeScenarioDevice(devices)
  const code = await inviteTo(ana, report.doc, carla.author, 'viewer')
  await carla.start()
  await ana.connectTo(carla, report.doc)
  await comeIn(carla, report.doc, code)
  await allAreUsers([ana, carla], report.doc)
  const hers = await ComposesWindow.open(await openWindow(carla), report.doc, 'Carla\'s window')
  await expect(hers.window.page.getByTestId('viewer-note')).toBeVisible()
  await expect.poll(() => hers.paragraphs(), { timeout: SHOW_MS }).toEqual(REPORT)
  expect(wordParagraphs(await (await ExportDialog.on(hers)).saves())).toEqual(REPORT)
})
