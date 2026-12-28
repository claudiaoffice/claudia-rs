// An import's request that answers when a test says so, and what a device tells of a Word file.
import type { ImportRequest, SentFile } from '~/lib/import-request'
import type { FileToImport, ImportLoss } from '~/lib/protocol-4.generated'

export const TWO_FOOTNOTES: ImportLoss = { kind: 'footnote', effect: 'changed', count: 2, details: [] }

export function toldOf(more: Partial<FileToImport> = {}): FileToImport {
  return { import: 'token-1', name: 'Report.docx', format: 'docx', app: 'composes', size: 48 * 1024, suggested_name: 'Report', losses: [TWO_FOOTNOTES], ...more }
}

/** A sent file in a test's hands. */
export class ScriptedRequest implements ImportRequest {
  answer: Promise<SentFile>
  aborted = false
  private held = false
  private resolve: (answer: SentFile) => void = () => {}

  constructor(
    readonly file: File,
    readonly progress: (fraction: number) => void,
  ) {
    this.answer = new Promise((resolve) => (this.resolve = resolve))
  }

  isHeld = () => this.held

  /** The device read the file, and holds it. */
  reads(told = toldOf()) {
    this.held = true
    this.resolve({ held: told })
  }

  says(answer: SentFile) {
    this.resolve(answer)
  }

  /** The answer ends: the device has forgotten the file. */
  ends() {
    this.held = false
  }

  abort() {
    this.aborted = true
    this.held = false
    this.resolve({ cancelled: true })
  }
}
