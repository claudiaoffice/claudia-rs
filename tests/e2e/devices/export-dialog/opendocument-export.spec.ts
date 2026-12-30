// doc/specs/e18-10/opendocument.feature in the window (Taiga #1235): Ana saves her text as an OpenDocument text. The rest of the
// dialog, which knows no file format, is tested in `word-export.spec.ts`; that LibreOffice reads the files, in Rust.
import { expect } from '../harness/fixtures.js'
import { ExportDialog, odtParagraphs, partsOf } from '../harness/export-dialog.js'
import { ImportDialog, wordFile } from '../harness/import-dialog.js'
import { REPORT, exportTest as test, importTest, imported } from '../harness/office-tests.js'

const ODT = 'OpenDocument (.odt)'

test('[must not break: E18.10] Ana exports a text for LibreOffice, and Ben sends it back unchanged', async ({ desk: { ana, report }, openWindow }) => {
  const exporting = await ExportDialog.on(report)
  await exporting.pickFormat(ODT)
  const file = await exporting.saves()
  expect([file.name, odtParagraphs(file)]).toEqual(['Report.odt', REPORT])
  await expect(exporting.dialog.getByRole('status')).toContainText('Saved.')
  await expect(exporting.dialog.getByRole('status')).toContainText('Everything in the text is in the file.')
  await expect(exporting.dialog.getByText(/^OpenDocument · \d+ kB$/)).toBeVisible()

  const importing = await ImportDialog.on(await openWindow(ana))
  await importing.pick(file)
  await expect(importing.dialog.getByText('Everything in this file comes along.')).toBeVisible()
  await importing.fillIn()
  expect(await (await imported(importing)).paragraphs()).toEqual(REPORT)
})

test('Word is offered first, whatever she chose the last time', async ({ desk: { report } }) => {
  for (const time of ['first', 'second']) {
    const exporting = await ExportDialog.on(report)
    const formats = exporting.dialog.getByLabel('Save as')
    await expect(formats.getByRole('option')).toHaveText(['Word (.docx)', ODT, 'Markdown (.md)'])
    await expect(formats.getByRole('option', { selected: true }), time).toHaveText('Word (.docx)')
    await exporting.pickFormat(ODT)
    await exporting.saves()
    await exporting.button('Done').click()
  }
})

test('Words that are easily damaged, and nothing but the text', async ({ desk: { report } }) => {
  const words = ['Grüße, Žofie, 你好', '🙂 👩‍👩‍👧', 'a < b & c > d', '   three  spaces']
  await report.type(' Ben is always late.')
  await report.settle()
  await report.press('Backspace', ' Ben is always late.'.length)
  await report.press('Enter')
  for (const each of words) {
    await report.press('Enter')
    await report.window.page.keyboard.insertText(each)
  }
  const exporting = await ExportDialog.on(report)
  await exporting.pickFormat(ODT)
  const file = await exporting.saves()
  expect(odtParagraphs(file)).toEqual([...REPORT, '', ...words])
  for (const [name, part] of partsOf(file)) expect(part, name).not.toMatch(/always late|Ana/)
})

importTest('A Word file goes on as an OpenDocument text', async ({ dialog }) => {
  await dialog.pick(wordFile('letter', 'Letter.docx'))
  await expect(dialog.dialog.getByText('Everything in this file comes along.')).toBeVisible()
  await dialog.fillIn()
  const letter = await imported(dialog)
  const exporting = await ExportDialog.on(letter)
  await exporting.pickFormat(ODT)
  const file = await exporting.saves()
  expect([file.name, odtParagraphs(file)]).toEqual(['Letter.odt', ['Dear Ben,', 'thank you for the bread.', '', 'Ana']])
})
