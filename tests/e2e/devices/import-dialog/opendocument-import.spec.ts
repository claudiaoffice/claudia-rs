// doc/specs/e18-10/opendocument.feature in the window (Taiga #1234): Ana imports what Ben wrote in LibreOffice the way she imports a
// Word file. What a file loses is tested in Rust; the rest of the dialog, which knows no file format, in `word-import.spec.ts`.
import { expect } from '../harness/fixtures.js'
import { SHOW_MS } from '../harness/composes-window.js'
import { listed, odtFile, officeFile, wordFile, type FileOnDisk, type ImportDialog } from '../harness/import-dialog.js'
import { importTest as test, imported } from '../harness/office-tests.js'

const ALL_OF_IT = 'Everything in this file comes along.'

test('[must not break: E18.10] A letter with two footnotes', async ({ ana, dialog }) => {
  await dialog.pick(odtFile('report'))
  await expect(dialog.dialog.getByText(/^OpenDocument · \d+ kB$/)).toBeVisible()
  expect(await dialog.listOf('Comes along changed')).toEqual(['Footnotes (2) | Their words come in as plain paragraphs at the end of the text.'])
  await expect(dialog.dialog.getByText('Everyone on this document will see that it came from Letter.odt.')).toBeVisible()
  expect([ana.filesSeen(), await listed(ana)]).toEqual([[], []])

  await dialog.fillIn()
  const window = await imported(dialog)
  await expect(dialog.page.getByRole('heading', { level: 1 })).toHaveText('Letter')
  expect(await window.paragraphs()).toEqual(['One.', 'Two.', 'Three.', 'The first note.', 'The second note.'])
  expect(ana.filesSeen()).toEqual(['Letter.claudia'])
})

test('A plain letter from LibreOffice, dropped on the page', async ({ dialog }) => {
  await expect(dialog.page.getByText('Word and OpenDocument texts, or drop one anywhere on this page.')).toBeVisible()
  await dialog.drop(odtFile('letter-of-libreoffice'))
  await expect(dialog.dialog.getByText(ALL_OF_IT)).toBeVisible()
  await dialog.fillIn()
  expect(await (await imported(dialog)).paragraphs()).toEqual(['Dear Ben,', '', 'thank  you for the bread.', 'Ana'])
})

test('Changes Ben tracked in LibreOffice', async ({ dialog }) => {
  await dialog.pick(odtFile('tracked-changes-in-words'))
  await expect(dialog.dialog.getByText('The text comes in as if all were accepted.')).toBeVisible()
  await dialog.fillIn()
  const text = (await (await imported(dialog)).paragraphs()).join('\n')
  expect(text).toContain('new')
  expect(text).not.toMatch(/\bold\b/)
})

test('Ben has kept earlier versions in the file', async ({ dialog }) => {
  await dialog.pick(odtFile('two-earlier-versions'))
  await expect(dialog.button('Import')).toBeVisible()
  expect(await dialog.listOf('Won’t come along')).toEqual(['Earlier versions (2) | Only the text as it was last saved comes in.'])
  await dialog.fillIn()
  expect(await (await imported(dialog)).paragraphs()).toEqual(['As Ben last saved it.'])
})

/** What the dialog says of `file`, which is then given up. */
async function saidOf(dialog: ImportDialog, file: FileOnDisk): Promise<string> {
  await dialog.pick(file)
  await expect(dialog.button('Import'), file.name).toBeVisible()
  const said = await dialog.dialog.innerText()
  await dialog.button('Cancel').click()
  // Of the format only its name, and how large the file is.
  return said.replace(/^(Word|OpenDocument) · \d+ kB$/m, '')
}

test('The same text as a Word file and as an OpenDocument text', async ({ dialog }) => {
  for (const file of ['look', 'table-of-bread', 'words-in-text-box', 'comment-header-footer', 'macro']) {
    const word = await saidOf(dialog, wordFile(file, 'Letter'))
    expect(word, file).toMatch(/Won’t come along|Comes along changed/i)
    // Of the two text boxes in the file only one is in the Word file.
    const same = file === 'words-in-text-box' ? 'text-box' : file
    expect(await saidOf(dialog, odtFile(same, 'Letter')), file).toBe(word)
  }
})

test('The file has the wrong ending', async ({ dialog }) => {
  await dialog.pick(odtFile('letter', 'Letter.docx'))
  await expect(dialog.dialog.getByText(ALL_OF_IT)).toBeVisible()
  await expect(dialog.dialog.getByText(/^OpenDocument · /)).toBeVisible()
  await dialog.button('Cancel').click()
  await dialog.pick(wordFile('letter', 'Letter.odt'))
  await expect(dialog.dialog.getByText(/^Word · /)).toBeVisible()
  await dialog.fillIn()
  expect((await (await imported(dialog)).paragraphs())[0]).toBe('Dear Ben,')
})

test('A template', async ({ ana, dialog }) => {
  await dialog.pick(officeFile('odt/Letterhead.ott', 'Letterhead.ott'))
  await expect(dialog.dialog.getByText(ALL_OF_IT)).toBeVisible()
  await dialog.fillIn()
  expect(await (await imported(dialog)).paragraphs()).toEqual(['Dear'])
  expect(ana.filesSeen()).toEqual(['Letterhead.claudia'])
})

test('A file that can\'t be imported, and then another one', async ({ ana, dialog }) => {
  const WHICH = 'claudia imports Word and OpenDocument texts here.'
  const refused: [file: FileOnDisk, says: string, helps: string][] = [
    [odtFile('password'), 'Letter.odt is protected with a password, and claudia can’t open it.', 'Save it without the password'],
    [odtFile('damaged'), 'Letter.odt is damaged, and claudia can’t read it.', 'If another program still opens it'],
    [odtFile('Holiday', 'Holiday.odt'), 'Holiday.odt is not an OpenDocument file. It is a picture with another name.', WHICH],
    [officeFile('odt/table.ods', 'Prices.ods'), 'Prices.ods is of a kind that claudia can’t import.', WHICH],
    [officeFile('odt/table.ods', 'Prices.odt'), 'Prices.odt is of a kind that claudia can’t import. It is a table with another name.', WHICH],
    [officeFile('odt/presentation.odp', 'Talk.odp'), 'Talk.odp is of a kind that claudia can’t import.', WHICH],
    [officeFile('odt/flat-letter.fodt', 'Letter.fodt'), 'Letter.fodt is of a kind that claudia can’t import.', 'Save it as .odt in the program it comes from, then import it again.'],
    [odtFile('unpacks-to-very-much', 'Archive.odt'), 'Archive.odt has more text than claudia can import at once.', 'Split it into smaller files'],
  ]
  // The browser logs each refusal of the route, whatever the page makes of it.
  dialog.window.expectedErrors.push('422', '/api/imports')
  let chooser = dialog.page.getByRole('button', { name: 'Open a File…' })
  for (const [file, says, helps] of refused) {
    await dialog.pickWith(chooser, file)
    const alert = dialog.dialog.getByRole('alert')
    await expect(alert.locator('p')).toHaveText([says, new RegExp(`^${helps}`), 'No document was made.'], { timeout: 3 * SHOW_MS })
    chooser = dialog.button('Choose another file…')
  }
  await dialog.pickWith(chooser, odtFile('letter'))
  await expect(dialog.dialog.getByText(ALL_OF_IT)).toBeVisible()
  expect(ana.filesSeen()).toEqual([])
})
