// doc/specs/e18-10/word-import.feature in the window (Taiga #1233, #1236, #1237): what the import dialog says, and what it does.
// What a file loses is tested in Rust, and the route without a dialog in `imports/word-import.spec.ts`.
import { test as base, expect } from '../harness/fixtures.js'
import type { HarnessDevice } from '../harness/devices.js'
import { ComposesWindow, IDLE_PASSED_MS, SHOW_MS, keptParagraphs, startScenarioDevice } from '../harness/composes-window.js'
import { ImportDialog, listed, wordFile } from '../harness/import-dialog.js'
import { PASSWORD } from '../harness/signing-in.js'

const test = base.extend<{ ana: HarnessDevice; dialog: ImportDialog }>({
  ana: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  dialog: async ({ ana, openWindow }, use) => {
    await use(await ImportDialog.on(await openWindow(ana)))
  },
})

const FOOTNOTES = 'Footnotes (2) | Their words come in as plain paragraphs at the end of the text.'
const imported = (dialog: ImportDialog) => ComposesWindow.openedBy(dialog.window, () => dialog.button('Import').click())

test('[must not break: E18.10] A report with two footnotes', async ({ ana, dialog }) => {
  await dialog.pick(wordFile('report'))
  await expect(dialog.dialog.getByRole('heading', { name: 'Comes along changed' })).toBeVisible()
  expect(await dialog.listOf('Comes along changed')).toEqual([FOOTNOTES])
  await expect(dialog.dialog.getByText('Everyone on this document will see that it came from Report.docx.')).toBeVisible()
  await expect(dialog.dialog.getByLabel('Name', { exact: true })).toHaveValue('Report')
  expect([ana.filesSeen(), await listed(ana)]).toEqual([[], []])

  await dialog.fillIn()
  const window = await imported(dialog)
  await expect(dialog.page.getByRole('heading', { level: 1 })).toHaveText('Report')
  const [one, two, three, ...notes] = await window.paragraphs()
  expect([one, two, three]).toEqual(['One.', 'Two.', 'Three.'])
  expect(notes).toHaveLength(2)
  expect(ana.filesSeen()).toEqual(['Report.claudia'])

  // It is a text like any other: typed in, and kept.
  await window.caretAfter('Three.')
  await window.type(' Four.')
  await expect.poll(() => keptParagraphs(ana, window.doc), { timeout: IDLE_PASSED_MS }).toEqual(['One.', 'Two.', 'Three. Four.', ...notes])
})

test('Ana cancels', async ({ ana, dialog }) => {
  const givenUp = dialog.page.waitForEvent('requestfailed', (request) => request.url().endsWith('/api/imports'))
  await dialog.pick(wordFile('report'))
  await dialog.fillIn()
  await dialog.button('Cancel').click()
  await givenUp
  await expect(dialog.dialog).toBeHidden()
  expect([ana.filesSeen(), await listed(ana)]).toEqual([[], []])
})

test('Nothing is lost', async ({ dialog }) => {
  await dialog.pick(wordFile('letter', 'Letter.docx'))
  await expect(dialog.dialog.getByText('Everything in this file comes along.')).toBeVisible()
  await expect(dialog.dialog.getByRole('list')).toHaveCount(0)
  await dialog.fillIn()
  expect(await (await imported(dialog)).paragraphs()).toHaveLength(4)
})

test('What is gone comes before what is changed', async ({ dialog }) => {
  await dialog.pick(wordFile('comments-header-table'))
  await expect(dialog.dialog.getByRole('heading', { level: 3 })).toHaveText(['Won’t come along', 'Comes along changed'])
  expect(await dialog.listOf('Won’t come along')).toEqual([
    'Comments (3) | What they say won’t be in the document.',
    'Header or footer | The line on top or at the bottom of every page.',
  ])
  expect(await dialog.listOf('Comes along changed')).toEqual(['Table | Its words come in as plain text, row by row.'])
})

test('The report speaks of things Ana knows, and no words get lost', async ({ dialog }) => {
  const files: [file: string, gone: string[], changed: string[]][] = [
    ['forty-footnotes', [], ['Footnotes (40) | Their words come in as plain paragraphs at the end of the text.']],
    ['look', [], ['The look of the words | Bold words, headings and lists come in as plain paragraphs.']],
    ['words-in-table', [], ['Table | Its words come in as plain text, row by row.']],
    ['words-in-form-field', [], ['Form field | Its words come in as plain text.']],
    ['words-in-text-box', [], ['Text box | Its words come in after the paragraph it belongs to.']],
    ['words-in-footnote', [], ['Footnote | Its words come in as plain paragraphs at the end of the text.']],
    ['macro', ['Macros | claudia doesn’t take programs from a file.'], []],
  ]
  for (const [file, gone, changed] of files) {
    await dialog.pick(wordFile(file))
    await expect(dialog.button('Import'), file).toBeVisible()
    for (const [head, lines] of [['Won’t come along', gone], ['Comes along changed', changed]] as const) {
      const said = lines.length ? await dialog.listOf(head) : []
      expect(said, file).toEqual(lines.length ? expect.arrayContaining([...lines]) : [])
    }
    await dialog.button('Cancel').click()
  }
  await dialog.pick(wordFile('something-unknown'))
  await expect(dialog.dialog.getByText(/^(Something|Things) claudia doesn’t know/)).toBeVisible()
  await expect(dialog.dialog.getByText('Everything in this file comes along.')).toHaveCount(0)
})

test('Changes Ben tracked come in as if accepted', async ({ dialog }) => {
  await dialog.pick(wordFile('tracked-changes'))
  await expect(dialog.dialog.getByText('The text comes in as if all were accepted.')).toBeVisible()
  await dialog.fillIn()
  const text = (await (await imported(dialog)).paragraphs()).join('\n')
  expect(text).toContain('Say new words.')
  expect(text).not.toMatch(/\bold\b/)
})

test('A file that can\'t be imported, and then another one', async ({ ana, dialog }) => {
  const refused: [file: string, name: string, says: string][] = [
    ['password', 'Secret.docx', 'Secret.docx is protected with a password, and claudia can’t open it.'],
    ['damaged', 'Report.docx', 'Report.docx is damaged, and claudia can’t read it.'],
    ['too-much-text', 'Archive.docx', 'Archive.docx has more text than claudia can import at once.'],
    ['Holiday', 'Holiday.docx', 'Holiday.docx is not a Word file. It is a picture with another name.'],
    ['Holiday', 'Holiday.png', 'Holiday.png is of a kind that claudia can’t import.'],
  ]
  // The browser logs each refusal of the route, whatever the page makes of it.
  dialog.window.expectedErrors.push('422', '/api/imports')
  await dialog.pick(wordFile(refused[0]?.[0] ?? '', refused[0]?.[1]))
  for (const [k, [, , says]] of refused.entries()) {
    // A debug build takes some seconds to read the largest of them.
    await expect(dialog.dialog.getByRole('alert')).toContainText(says, { timeout: 3 * SHOW_MS })
    await expect(dialog.dialog.getByRole('alert')).toContainText('No document was made.')
    const [file, name] = refused[k + 1] ?? ['report', 'Report.docx']
    await dialog.pickWith(dialog.button('Choose another file…'), wordFile(file, name))
  }
  await expect(dialog.button('Import')).toBeVisible()
  expect(ana.filesSeen()).toEqual([])
  await dialog.fillIn()
  expect((await (await imported(dialog)).paragraphs())[0]).toBe('One.')
})

test('A password that is refused costs nothing but another one', async ({ ana, dialog }) => {
  let sent = 0
  dialog.page.on('request', (request) => (sent += request.url().endsWith('/api/imports') ? 1 : 0))
  await dialog.pick(wordFile('report'))
  await dialog.fillIn('Ana', 'short')
  await dialog.button('Import').click()
  await expect(dialog.dialog.getByRole('alert')).toContainText('Choose a password of at least 8 characters')
  const password = dialog.dialog.getByRole('textbox', { name: 'Password' })
  await expect(password).toBeFocused()
  expect(ana.filesSeen()).toEqual([])
  await password.fill(PASSWORD)
  await imported(dialog)
  expect([sent, ana.filesSeen()]).toEqual([1, ['Report.claudia']])
})

test('claudia was started again while Ana read the report', async ({ ana, dialog }) => {
  await dialog.pick(wordFile('report'))
  await dialog.fillIn()
  await ana.stop()
  dialog.window.expectedErrors.push('/api/imports', 'ERR_CONNECTION_REFUSED', 'ERR_INCOMPLETE_CHUNKED_ENCODING')
  await dialog.button('Import').click()
  await expect(dialog.dialog.getByRole('alert')).toContainText('claudia couldn’t read the file again.')
  await expect(dialog.button('Import')).toBeFocused()
  await ana.start()
  expect((await (await imported(dialog)).paragraphs())[0]).toBe('One.')
})

test('The import with the keyboard alone', async ({ dialog }) => {
  await dialog.pick(wordFile('comments-header-table'))
  const name = dialog.dialog.getByLabel('Name', { exact: true })
  await expect(name).toBeFocused()
  await dialog.page.keyboard.press('Escape')
  await expect(dialog.dialog).toBeHidden()

  await dialog.pick(wordFile('comments-header-table'))
  await expect(name).toBeFocused()
  await dialog.page.keyboard.type('Minutes') // over the name suggested
  await dialog.page.keyboard.press('Tab')
  await expect(dialog.dialog.getByLabel('Your name')).toBeFocused()
  await dialog.page.keyboard.type('Ana')
  await dialog.page.keyboard.press('Tab')
  await expect(dialog.dialog.getByRole('textbox', { name: 'Password' })).toBeFocused()
  await dialog.page.keyboard.type(PASSWORD)
  await dialog.page.keyboard.press('Tab')
  await expect(dialog.dialog.getByRole('button', { name: 'Show password' })).toBeFocused()
  await dialog.page.keyboard.press('Tab')
  await expect(dialog.button('Import')).toBeFocused()
  await expect(dialog.button('Import')).toHaveAccessibleDescription(/Won’t come along Comments \(3\).*Comes along changed Table.*it came from Report\.docx\./)
  await ComposesWindow.openedBy(dialog.window, () => dialog.page.keyboard.press('Enter'))
  await expect(dialog.page.getByRole('heading', { level: 1 })).toHaveText('Minutes', { timeout: SHOW_MS })
})

test('File > Import from Disk in an open document', async ({ ana, dialog }) => {
  const { page } = dialog
  await dialog.pick(wordFile('letter', 'Letter.docx'))
  await dialog.fillIn()
  await imported(dialog)
  await page.getByRole('menuitem', { name: 'File', exact: true }).click()
  await page.getByRole('menuitem', { name: 'Open', exact: true }).click()
  await dialog.pickWith(page.getByRole('menuitem', { name: /^Import from Disk…/ }), wordFile('report'))
  await expect(dialog.dialog.getByRole('list', { name: 'Comes along changed' })).toBeVisible()
  await dialog.fillIn()
  await dialog.button('Import').click()
  await expect(page.locator('h1[data-document]')).toHaveText('Report', { timeout: SHOW_MS })
  await expect(page.getByTestId('text')).toContainText('Three.')
  expect(ana.filesSeen()).toEqual(['Letter.claudia', 'Report.claudia'])
})
