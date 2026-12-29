// A document on its way into a file (D3256, D3259): what the device is asked, in which order, and when a file is saved.
import { describe, expect, it } from 'vitest'
import type { ExportFormat } from '~/lib/export-formats'
import { useFileExport } from '~/lib/file-export'
import type { MadeFile } from '~/lib/window-session'
import { Computer, MADE_UP, NOTES, ScriptedFiles, WORD, lost, madeOf } from './support/export'

const PROPOSALS = [lost('tracked-change', 'gone', 2)]
const NOT_SAVED = 'Something went wrong, and the file wasn’t saved. Try again.'

function make(files: ScriptedFiles | undefined, formats: ExportFormat[] = [WORD, NOTES], name = 'Report') {
  const computer = new Computer()
  const session = { flush: () => Promise.resolve(), ...(files ? { officeFiles: files } : {}) }
  return { computer, files, exporting: useFileExport({ name: () => name, formats, session, save: computer.save }) }
}

/** An export that has told what the file can't hold. */
async function telling(files: ScriptedFiles, formats?: ExportFormat[]) {
  const all = make(files, formats)
  await all.exporting.start()
  expect([all.exporting.phase.value, all.computer.saved]).toEqual(['telling', []])
  return all
}

describe('an export in which nothing is lost', () => {
  it('[must not break: E18.10] is saved at once, and the device may forget the file', async () => {
    const files = new ScriptedFiles([madeOf()])
    const { exporting, computer } = make(files)
    await exporting.start()
    expect(files.asked).toEqual(['make docx', 'fetch token-1', 'give up'])
    expect(computer.saved).toEqual([['Report.docx', 'PK']])
    expect([exporting.phase.value, exporting.losses.value, exporting.size.value]).toEqual(['saved', [], 2])
    exporting.cancel()
    expect(files.asked).toHaveLength(3)
  })

  it('is made once, however often the button is pressed', async () => {
    const files = new ScriptedFiles([madeOf()])
    const { exporting } = make(files)
    await Promise.all([exporting.start(), exporting.start(), exporting.saveNow()])
    expect(files.asked.filter((asked) => asked.startsWith('make'))).toHaveLength(1)
  })

  it('says where a desktop window saved it', async () => {
    const { exporting, computer } = make(new ScriptedFiles([madeOf()]))
    computer.answers = [{ kind: 'saved', path: '/home/ana/Report.docx' }]
    await exporting.start()
    expect([exporting.phase.value, exporting.savedTo.value]).toEqual(['saved', '/home/ana/Report.docx'])
  })
})

describe('a file that can’t hold everything', () => {
  it('[must not break: E18.10] is saved only once Save is pressed', async () => {
    const files = new ScriptedFiles([madeOf(PROPOSALS)])
    const { exporting, computer } = await telling(files)
    expect(exporting.losses.value).toEqual(PROPOSALS)
    expect(files.asked).toEqual(['make docx'])
    await exporting.saveNow()
    expect(files.asked).toEqual(['make docx', 'fetch token-1', 'give up'])
    expect([exporting.phase.value, computer.saved.length]).toEqual(['saved', 1])
  })

  it('is forgotten when she cancels, or picks another format', async () => {
    const files = new ScriptedFiles([madeOf(PROPOSALS), madeOf()])
    const { exporting, computer } = await telling(files)
    exporting.another()
    expect([exporting.phase.value, exporting.losses.value, files.asked]).toEqual(['choosing', null, ['make docx', 'give up']])
    await exporting.saveNow()
    expect(computer.saved).toEqual([])
    await exporting.start()
    expect(computer.saved).toHaveLength(1)

    const cancelled = await telling(new ScriptedFiles([madeOf(PROPOSALS)]))
    cancelled.exporting.cancel()
    expect([cancelled.files!.asked, cancelled.computer.saved]).toEqual([['make docx', 'give up'], []])
  })

  // The later formats (E18.10): an entry in the list, whatever its app, and nothing else.
  it('[must not break: E18.10] may be of a format and an app that this build doesn’t know', async () => {
    const files = new ScriptedFiles([madeOf([lost('chart', 'changed', 3)])])
    const { exporting, computer } = await telling(files, [MADE_UP])
    await exporting.saveNow()
    expect([files.asked[0], computer.saved[0]![0]]).toEqual(['make lantern', 'Report.lantern'])
  })
})

describe('an export that goes wrong', () => {
  it('says that nothing was saved, and can be tried again', async () => {
    const files = new ScriptedFiles([{ refused: 'failed' }, madeOf()], ['failed'])
    const { exporting, computer } = make(files)
    await exporting.start()
    expect([exporting.phase.value, exporting.error.value]).toEqual(['choosing', NOT_SAVED])
    await exporting.start() // made, but not fetched
    expect([exporting.phase.value, exporting.error.value, computer.saved]).toEqual(['choosing', NOT_SAVED, []])
    const again = await telling(new ScriptedFiles([madeOf(PROPOSALS)], ['failed']))
    await again.exporting.saveNow()
    expect([again.exporting.phase.value, again.exporting.error.value]).toEqual(['telling', NOT_SAVED])
    await again.exporting.saveNow()
    expect([again.exporting.phase.value, again.exporting.error.value]).toEqual(['saved', ''])
  })

  it('offers a format no more that this claudia doesn’t write', async () => {
    const { exporting } = make(new ScriptedFiles([{ refused: 'not_built' }]))
    await exporting.start()
    expect(exporting.offered.value).toEqual([NOTES])
    expect([exporting.chosen.value, exporting.error.value]).toEqual([NOTES, 'This is not in this build yet.'])
  })

  it('says why the computer couldn’t save it, and nothing when she closed the computer’s own dialog', async () => {
    const { exporting, computer } = await telling(new ScriptedFiles([madeOf(PROPOSALS)]))
    computer.answers = [new Error('the disk is full'), { kind: 'cancelled' }]
    await exporting.saveNow()
    expect([exporting.phase.value, exporting.error.value]).toEqual(['telling', 'The file could not be saved: the disk is full'])
    await exporting.saveNow()
    expect([exporting.phase.value, exporting.error.value]).toEqual(['telling', ''])
  })

  it('is given up while the file is made: the late answer changes nothing', async () => {
    let answer: (made: MadeFile) => void = () => {}
    const files = new ScriptedFiles([new Promise((resolve) => (answer = resolve))])
    const { exporting, computer } = make(files)
    const started = exporting.start()
    exporting.cancel()
    answer(madeOf())
    await started
    expect([files.asked, computer.saved, exporting.error.value]).toEqual([['make docx', 'give up'], [], ''])
  })
})

describe('a file that the device has forgotten (D3259)', () => {
  const later = (losses = PROPOSALS) => madeOf(losses, { export: 'token-2' })

  it('[must not break: E18.10] is made again, and saved when she has read the same of it', async () => {
    const files = new ScriptedFiles([madeOf(PROPOSALS), later()], ['forgotten'])
    const { exporting, computer } = await telling(files)
    await exporting.saveNow()
    expect(files.asked).toEqual(['make docx', 'fetch token-1', 'make docx', 'fetch token-2', 'give up'])
    expect([exporting.phase.value, computer.saved.length]).toEqual(['saved', 1])
  })

  it('[must not break: E18.10] is not saved when it can’t hold other things now: she reads them first', async () => {
    const files = new ScriptedFiles([madeOf(PROPOSALS), later([lost('tracked-change', 'gone', 3)])], ['forgotten'])
    const { exporting, computer } = await telling(files)
    await exporting.saveNow()
    expect([exporting.phase.value, computer.saved, exporting.losses.value![0]!.count]).toEqual(['telling', [], 3])
    expect(exporting.error.value).toBe('The document has changed since you pressed Export. Read again what won’t be in the file, then press Save.')
    await exporting.saveNow()
    expect(files.asked.slice(-2)).toEqual(['fetch token-2', 'give up'])
    expect(computer.saved).toHaveLength(1)
  })

  it('is saved when it can hold everything now', async () => {
    const { exporting } = await telling(new ScriptedFiles([madeOf(PROPOSALS), later([])], ['forgotten']))
    await exporting.saveNow()
    expect([exporting.phase.value, exporting.losses.value]).toEqual(['saved', []])
  })

  it('is made again once for each press, and the list stays when that fails', async () => {
    const files = new ScriptedFiles([madeOf(PROPOSALS), later(), { refused: 'failed' }], ['forgotten', 'forgotten', 'forgotten'])
    const { exporting, computer } = await telling(files)
    await exporting.saveNow()
    expect([exporting.phase.value, exporting.error.value]).toEqual(['telling', NOT_SAVED])
    await exporting.saveNow()
    expect([exporting.phase.value, exporting.losses.value, computer.saved]).toEqual(['telling', PROPOSALS, []])
    expect(files.asked.filter((asked) => asked.startsWith('make'))).toHaveLength(3)
  })

  it('is made again, too, when it was forgotten before it was fetched at once', async () => {
    const { exporting } = make(new ScriptedFiles([madeOf(), later([])], ['forgotten']))
    await exporting.start()
    expect(exporting.phase.value).toBe('saved')
  })
})

describe('what the window writes by itself', () => {
  it('is saved without the device, and says nothing of losses', async () => {
    const files = new ScriptedFiles([])
    const { exporting, computer } = make(files)
    exporting.chosen.value = NOTES
    await exporting.start()
    expect([files.asked, computer.saved]).toEqual([[], [['Report.txt', 'notes']]])
    expect([exporting.phase.value, exporting.losses.value]).toEqual(['saved', null])
  })

  it('is all that is offered where no device makes files', () => {
    expect(make(undefined).exporting.offered.value).toEqual([NOTES])
  })
})
