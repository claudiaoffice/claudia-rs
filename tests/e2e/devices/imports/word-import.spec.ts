// doc/specs/e18-10/word-import.feature on real devices, as far as no dialog is needed (Taiga #1233): the file goes to the
// device as the dialog sends it, and Import is the hello of the new document's window. What a file loses is tested in Rust.
import { copyFileSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { test, expect } from '../harness/fixtures.js'
import { ROOT, type HarnessDevice } from '../harness/devices.js'
import { CONVERGE_MS, START, are, converge, startMesh } from '../harness/convergence.js'
import { pickFile, type PickedFile } from '../harness/importing.js'
import { Refusal, ScriptedWindow, unlock } from '../harness/scripted-window.js'

const WORD_FILES = join(ROOT, 'tests', 'office', 'docx')
const wordFile = (name: string) => new Uint8Array(readFileSync(join(WORD_FILES, `${name}.docx`)))

/** Picks a Word file that can be imported. */
async function picks(device: HarnessDevice, name: string, bytes: Uint8Array<ArrayBuffer>): Promise<PickedFile> {
  const picked = await pickFile(device, name, bytes)
  if ('refused' in picked) throw new Error(`${name} was refused: ${picked.refused}`)
  return picked
}

/** The names on the front page. */
async function listed(device: HarnessDevice): Promise<string[]> {
  const answer = (await (await fetch(`${device.url}/api/docs`)).json()) as { documents: { name: string }[] }
  return answer.documents.map((document) => document.name)
}

test('A report with two footnotes; The Word file stays as it is', async ({ devices }, testInfo) => {
  const ana = devices.make()
  await ana.start()
  const onDisk = testInfo.outputPath('Report.docx')
  copyFileSync(join(WORD_FILES, 'report.docx'), onDisk)
  const before = readFileSync(onDisk)
  const picked = await picks(ana, 'Report.docx', new Uint8Array(readFileSync(onDisk)))
  expect(picked.told.losses).toMatchObject([{ kind: 'footnote', effect: 'changed', count: 2 }])
  expect(ana.filesSeen()).toEqual([])
  expect(await listed(ana)).toEqual([])

  const window = await picked.import(picked.told.suggested_name)
  expect(ana.filesSeen()).toEqual(['Report.claudia'])
  const read = await window.texts()
  expect(read).toHaveLength(5)
  await window.caretAtEndOf(0)
  expect((await window.type(' changed')).refused).toBeNull()
  expect((await window.texts())[0]).toBe(`${read[0] ?? ''} changed`)
  expect(readFileSync(onDisk).equals(before)).toBe(true)
  await expect(picked.import('Report')).rejects.toMatchObject({ code: 'import_gone' } satisfies Partial<Refusal>)
})

test('Ana cancels', async ({ devices }) => {
  const ana = devices.make()
  await ana.start()
  const picked = await picks(ana, 'Report.docx', wordFile('report'))
  picked.cancel()
  // Asked with a password that is too weak: while the file is still held, nothing is made by asking.
  const asked = async (): Promise<string> => picked.import('Report', { password: 'short' }).then(() => 'made', (error: unknown) => (error as Refusal).code)
  await expect.poll(asked, { timeout: CONVERGE_MS, intervals: [25] }).toBe('import_gone')
  expect(ana.filesSeen()).toEqual([])
  expect(await listed(ana)).toEqual([])
})

test('There is a "Report" already', async ({ devices }) => {
  const ana = devices.make()
  await ana.start()
  const first = await ScriptedWindow.open(ana, 'new', "Ana's window", { name: 'Report' })
  await first.caretAtEndOf(0)
  await first.type('mine')
  const second = await (await picks(ana, 'Report.docx', wordFile('report'))).import('Report')
  expect(second.doc).not.toBe(first.doc)
  expect(await first.texts()).toEqual(['mine'])
  expect(ana.filesSeen()).toHaveLength(2)
  expect(await listed(ana)).toEqual(['Report', 'Report'])
})

test("Ben's device has what Ana's import left, and where it came from", async ({ devices }) => {
  const [ana, ben] = [devices.make(), devices.make()]
  await ana.start()
  await ben.start()
  const window = await (await picks(ana, 'Report.docx', wordFile('report'))).import('Report')
  const text = await window.texts()
  await ana.connectTo(ben, window.doc)
  // Nobody is invited: only Ana can read it, on Ben's device too.
  await unlock(ben, window.doc, ana.author)
  await converge({ devices: [ben, ana], doc: window.doc }, are(text))
  // The registers of D3247, read by `RecordedImport` in Rust, are in what the two compare.
  const { main } = await ben.fingerprint(window.doc)
  expect(JSON.stringify(main)).toContain('import-losses')
})

// Must not break: E18.10. The key risk of reading files that anybody made: those who write are held up, or claudia ends.
test('The open documents don\'t notice; A small file that unpacks to something enormous [must not break: E18.10]', async ({ devices }) => {
  const thesis = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = thesis.devices
  if (!ana || !ben) throw new Error('two devices')
  try {
    const [anas, bens] = [await thesis.open(ana), await thesis.open(ben)]
    await anas.caretAtEndOf(0)
    await bens.caretAtEndOf(1)
    const farTooLarge = new Uint8Array(129 * 1024 * 1024)
    const words = ' while the file is read'
    const [byAna, byBen, ...refused] = await Promise.all([
      anas.type(words),
      bens.type(words),
      pickFile(ana, 'Report.docx', wordFile('damaged')),
      pickFile(ana, 'Archive.docx', wordFile('too-much-text')),
      pickFile(ana, 'Archive.docx', wordFile('unpacks-to-very-much')),
      pickFile(ana, 'Archive.docx', farTooLarge),
    ])
    expect(refused).toEqual([{ refused: 'damaged' }, { refused: 'too_large' }, { refused: 'too_large' }, { refused: 'file_too_large' }])
    expect([byAna, byBen]).toMatchObject([{ text: words, refused: null }, { text: words, refused: null }])
    const [first = '', second = '', ...rest] = START
    await converge(thesis, are([first + words, second + words, ...rest]))
    expect(await listed(ana)).toHaveLength(1)
  } finally {
    await thesis.down()
  }
})
