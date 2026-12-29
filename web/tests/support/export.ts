// A claudia device that makes files for other programs, in a test's hands; and a format of another app that no build has.
import type { ExportFormat } from '~/lib/export-formats'
import type { Saved } from '~/lib/download'
import type { FileFormat, FileToSave, Loss } from '~/lib/protocol-4.generated'
import type { MadeFile, OfficeFiles } from '~/lib/window-session'

export const WORD: ExportFormat = { kind: () => 'Word', ending: 'docx', writtenBy: { device: 'docx' } }
/** Slides of a program that nobody has, which can't hold a chart: one entry in the list, as every later format. */
export const MADE_UP: ExportFormat = { kind: () => 'Lantern', ending: 'lantern', writtenBy: { device: 'lantern' as FileFormat } }
export const NOTES: ExportFormat = { kind: () => 'Notes', ending: 'txt', writtenBy: { window: () => new Blob(['notes']) } }

export const lost = (kind: Loss['kind'], effect: Loss['effect'], count = 1, details: string[] = []): Loss => ({ kind, effect, count, details })
export const madeOf = (losses: Loss[] = [], more: Partial<FileToSave> = {}): MadeFile => ({
  made: { export: 'token-1', format: 'docx', size: 48 * 1024, losses, ...more },
})

/** Answers each request with the next of the answers it was given, and keeps what was asked for, in order. */
export class ScriptedFiles implements OfficeFiles {
  asked: string[] = []

  constructor(
    private makes: (MadeFile | Promise<MadeFile>)[],
    private fetches: (Blob | 'forgotten' | 'failed' | Promise<Blob>)[] = [],
  ) {}

  make(format: FileFormat) {
    this.asked.push(`make ${format}`)
    return Promise.resolve(this.makes.shift() ?? { refused: 'failed' as const })
  }

  fetch({ export: token }: FileToSave) {
    this.asked.push(`fetch ${token}`)
    return Promise.resolve(this.fetches.shift() ?? new Blob(['PK']))
  }

  giveUp() {
    this.asked.push('give up')
  }
}

/** The person's computer: what was saved on it, under which name. */
export class Computer {
  saved: [name: string, text: string][] = []
  answers: (Saved | Error)[] = []

  save = async (name: string, blob: Blob): Promise<Saved> => {
    const answer = this.answers.shift() ?? { kind: 'downloaded' }
    if (answer instanceof Error) throw answer
    if (answer.kind !== 'cancelled') this.saved.push([name, await blob.text()])
    return answer
  }
}
