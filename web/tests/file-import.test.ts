// A file from the computer that becomes a new document: where the import is, what is kept, and when the file is sent again.
import { describe, expect, it, vi } from 'vitest'
import { nextTick, ref } from 'vue'
import { useFileImport, type MadeDocument, type NewDocumentFields } from '~/lib/file-import'
import type { SentFile } from '~/lib/import-request'
import { ScriptedRequest, toldOf } from './support/import-request'

const REPORT = new File(['PK'], 'Report.docx')
const ANA: NewDocumentFields = { name: 'Report', user: 'Ana', password: 'Thesis-2027' }

function make(windowApp: string | null = null) {
  const requests: ScriptedRequest[] = []
  const makeDocument = vi.fn<(token: string, fields: NewDocumentFields) => Promise<MadeDocument>>(async () => 'made')
  const imports = useFileImport({
    origin: ref('http://d'),
    windowApp: ref(windowApp),
    make: makeDocument,
    send: (_, file, progress) => {
      const request = new ScriptedRequest(file, progress)
      requests.push(request)
      return request
    },
  })
  const last = () => requests.at(-1)!
  return { imports, requests, makeDocument, last }
}

/** Lets every answer that has come be taken in. */
const settled = () => new Promise((resolve) => setTimeout(resolve))

/** An import that asks the person, and what stands behind it. */
async function asking() {
  const all = make()
  void all.imports.take(REPORT)
  all.last().reads()
  await settled()
  expect(all.imports.phase.value).toBe('asking')
  return all
}

describe('picking a file', () => {
  it('reads it at once, then asks, and makes nothing', async () => {
    const { imports, last, makeDocument } = make()
    void imports.take(REPORT)
    expect([imports.file.value, imports.phase.value]).toEqual([REPORT, 'reading'])
    last().progress(0.4)
    expect(imports.sent.value).toBe(0.4)
    last().reads()
    await settled()
    expect([imports.phase.value, imports.told.value]).toEqual(['asking', toldOf()])
    expect(makeDocument).not.toHaveBeenCalled()
    expect(last().aborted).toBe(false)
  })

  it('says why it can’t be imported, and takes another file, or the same once more', async () => {
    const { imports, last, requests } = make()
    void imports.take(REPORT)
    last().says({ refused: { error: 'took_too_long' } })
    await settled()
    expect([imports.phase.value, imports.problem.value]).toEqual(['refused', { error: 'took_too_long' }])
    imports.again()
    expect([imports.phase.value, imports.problem.value, last().file]).toEqual(['reading', null, REPORT])
    last().reads()
    await settled()
    expect([imports.phase.value, requests.length]).toEqual(['asking', 2])
  })

  it('takes a second file in place of the first, which is let go', async () => {
    const { imports, requests } = make()
    const letter = new File([''], 'Letter.docx')
    void imports.take(REPORT)
    void imports.take(letter)
    expect(requests[0]!.aborted).toBe(true)
    requests[0]!.progress(0.9)
    requests[1]!.reads(toldOf({ name: 'Letter.docx' }))
    await settled()
    expect([imports.sent.value, imports.told.value?.name]).toEqual([0, 'Letter.docx'])
    void imports.take(REPORT)
    expect([requests[1]!.aborted, imports.told.value]).toEqual([true, null])
  })

  it('is refused by the desktop window of another app', async () => {
    const { imports, last } = make('computes')
    void imports.take(REPORT)
    last().reads()
    await settled()
    expect([imports.file.value, last().aborted]).toEqual([null, true])
    expect(imports.refusal.value).toBe('This is a text. Open it with Claudia Composes.')
  })

  it('lights the page up for a file dragged over it, and for nothing else, and takes what is dropped or picked', async () => {
    const { imports, requests } = make()
    const drag = (types: string[], files: File[] = []) => ({ dataTransfer: { types, files } }) as unknown as DragEvent
    imports.dragOver(drag(['text/plain']))
    expect(imports.dragging.value).toBe(false)
    imports.dragOver(drag(['Files']))
    expect(imports.dragging.value).toBe(true)
    imports.dropped(drag(['Files'], [REPORT]))
    expect([imports.dragging.value, requests.length]).toEqual([false, 1])
    const input = { files: [REPORT], value: 'Report.docx' }
    imports.picked({ target: input } as unknown as Event)
    expect([requests.length, input.value]).toEqual([2, ''])
    imports.dropped(drag(['Files']))
    expect(requests.length).toBe(2)
    const click = vi.fn()
    imports.choose({ click } as unknown as HTMLInputElement)
    expect(click).toHaveBeenCalled()
  })
})

describe('Import', () => {
  it('[must not break: E18.10] makes the document of what the person was told, and keeps the request until it is there', async () => {
    const { imports, last, makeDocument } = await asking()
    let made: (made: MadeDocument) => void = () => {}
    makeDocument.mockReturnValueOnce(new Promise((resolve) => (made = resolve)))
    const importing = imports.importAs(ANA)
    expect(imports.phase.value).toBe('making')
    void imports.importAs(ANA)
    void imports.take(new File([''], 'Letter.docx'))
    await nextTick()
    expect(makeDocument.mock.calls).toEqual([['token-1', ANA]])
    expect(last().aborted).toBe(false)
    made('made')
    await importing
    expect(imports.file.value).toBeNull()
  })

  it('keeps the file and its token when the password is refused, for one that isn’t', async () => {
    const { imports, requests, makeDocument } = await asking()
    const weak = { words: 'Choose a better password.', ofPassword: true }
    makeDocument.mockResolvedValueOnce(weak)
    await imports.importAs({ ...ANA, password: 'short' })
    expect([imports.phase.value, imports.error.value, imports.told.value]).toEqual(['asking', weak, toldOf()])
    await imports.importAs(ANA)
    expect(makeDocument.mock.calls.map(([token]) => token)).toEqual(['token-1', 'token-1'])
    expect(requests).toHaveLength(1)
    expect(imports.file.value).toBeNull()
  })

  it.each(['expired', 'replaced'])('sends the file again without asking when what was read has %s', async () => {
    const { imports, requests, last, makeDocument } = await asking()
    last().ends()
    await settled()
    expect(requests).toHaveLength(1)
    const importing = imports.importAs(ANA)
    expect(imports.phase.value).toBe('making')
    last().reads(toldOf({ import: 'token-2' }))
    await importing
    expect(requests.map(({ file }) => file)).toEqual([REPORT, REPORT])
    expect(makeDocument.mock.calls).toEqual([['token-2', ANA]])
  })

  it('sends it again when the device answers that it is gone, once', async () => {
    const { imports, requests, last, makeDocument } = await asking()
    makeDocument.mockResolvedValue('import_gone')
    const importing = imports.importAs(ANA)
    await settled()
    last().reads(toldOf({ import: 'token-2' }))
    await importing
    expect(makeDocument.mock.calls.map(([token]) => token)).toEqual(['token-1', 'token-2'])
    expect(requests).toHaveLength(2)
    expect(imports.phase.value).toBe('asking')
    expect(imports.error.value?.words).toContain('couldn’t read the file again')
  })

  it('shows what won’t come along anew, and makes nothing, when the file has changed meanwhile', async () => {
    const { imports, last, makeDocument } = await asking()
    last().ends()
    const importing = imports.importAs(ANA)
    last().reads(toldOf({ losses: [{ kind: 'picture', effect: 'gone', count: 1, details: [] }] }))
    await importing
    expect(makeDocument).not.toHaveBeenCalled()
    expect([imports.phase.value, imports.told.value?.losses[0]?.kind]).toEqual(['asking', 'picture'])
    expect(imports.error.value?.words).toContain('The file has changed')
    await imports.importAs(ANA)
    expect(makeDocument).toHaveBeenCalledOnce()
  })

  it('says that the file can’t be read again, and keeps what was typed for another try', async () => {
    const { imports, last } = await asking()
    const again = async (answer: SentFile) => {
      last().ends()
      const importing = imports.importAs(ANA)
      last().says(answer)
      await importing
    }
    await again({ refused: { error: 'interrupted' } })
    expect([imports.phase.value, imports.problem.value, imports.told.value]).toEqual(['asking', null, toldOf()])
    expect(imports.error.value?.words).toContain('couldn’t read the file again')
    await again({ refused: { error: 'damaged' } })
    expect([imports.phase.value, imports.problem.value]).toEqual(['refused', { error: 'damaged' }])
  })
})

describe('Cancel', () => {
  it('lets go of the file while it is read, while the person is asked, and after a refusal', async () => {
    const reading = make()
    void reading.imports.take(REPORT)
    reading.imports.cancel()
    await settled()
    expect([reading.last().aborted, reading.imports.file.value]).toEqual([true, null])
    const asked = await asking()
    asked.imports.cancel()
    expect([asked.last().aborted, asked.imports.file.value, asked.imports.told.value]).toEqual([true, null, null])
  })

  it('makes nothing more once pressed while the document is being made', async () => {
    const { imports, requests, makeDocument } = await asking()
    let answer: (made: MadeDocument) => void = () => {}
    makeDocument.mockReturnValueOnce(new Promise((resolve) => (answer = resolve)))
    const importing = imports.importAs(ANA)
    imports.cancel()
    answer('import_gone')
    await importing
    expect([requests.length, requests[0]!.aborted, makeDocument.mock.calls.length]).toEqual([1, true, 1])
    expect([imports.file.value, imports.error.value]).toEqual([null, null])
  })

  it('makes nothing once pressed while the file is sent again', async () => {
    const { imports, last, makeDocument } = await asking()
    last().ends()
    const importing = imports.importAs(ANA)
    imports.cancel()
    await importing
    expect(makeDocument).not.toHaveBeenCalled()
    void imports.take(REPORT)
    expect(imports.phase.value).toBe('reading')
  })
})
