// A file from the computer that becomes a new document (E18.10): picked, dropped on the page, or offered by the shell. The
// claudia device reads it at once and says what won't come along (D3254); nothing is made before the person presses
// Import, and Cancel forgets it in every phase.
import { computed, ref, shallowRef, type Ref } from 'vue'
import { translate as t } from './i18n'
import { IMPORTED_NOW } from './import-formats'
import { sendForImport, type ImportProblem, type ImportRequest, type SentFile } from './import-request'
import { chooseLocalFile } from './local-files'
import type { App, FileToImport } from './protocol-4.generated'

/** Where an import is: the file is being read, the person is asked, the document is being made, or it can't be imported. */
export type ImportPhase = 'reading' | 'asking' | 'making' | 'refused'

/** What the person typed for the new document. */
export interface NewDocumentFields {
  name: string
  user: string
  password: string
}

/** What came of asking for the document: made and shown, refused as the device no longer holds the file, or refused with
 *  words for the person, which may be about the password. */
export type MadeDocument = 'made' | 'import_gone' | ImportError

export interface ImportError {
  words: string
  ofPassword: boolean
}

export interface FileImportOptions {
  /** The device the file goes to. */
  origin: Ref<string>
  /** The app of the desktop window this page is in; `null` in a browser tab. */
  windowApp: Ref<string | null>
  /** Makes the document of the file that `token` names, and shows it. */
  make: (token: string, fields: NewDocumentFields) => Promise<MadeDocument>
  /** For a test to stand in for the device. */
  send?: (origin: string, file: File, onProgress: (fraction: number) => void) => ImportRequest
}

/** Why a desktop window doesn't take a file whose document is of another app (D444). */
const BELONGS_TO: Record<App, () => string> = {
  composes: () => t('This is a text. Open it with Claudia Composes.'),
  computes: () => t('This is a table. Open it with Claudia Computes.'),
  creates: () => t('These are slides. Open them with Claudia Creates.'),
}

export function useFileImport({ origin, windowApp, make, send = sendForImport }: FileImportOptions) {
  /** The file of the import dialog; `null` while there is none. */
  const file = shallowRef<File | null>(null)
  const phase = ref<ImportPhase>('reading')
  /** How much of the file is with the device (0 to 1). */
  const sent = ref(0)
  /** What the device read of it. */
  const told = shallowRef<FileToImport | null>(null)
  const problem = shallowRef<ImportProblem | null>(null)
  /** Why the document wasn't made; the person can press Import again. */
  const error = shallowRef<ImportError | null>(null)
  /** Counts the files taken and given up: whoever waited for an answer sees whether it is still wanted. */
  let turn = 0
  /** A file this window doesn't take, and why. */
  const refusal = ref('')
  /** A file from the computer is dragged over the page. */
  const dragging = ref(false)
  /** Kept until the document is there: what the device read is forgotten with it (D3254). */
  let request: ImportRequest | null = null

  const takes = computed(() => IMPORTED_NOW.toChoose())
  const accept = IMPORTED_NOW.endings

  function letGo() {
    turn += 1
    request?.abort()
    request = null
  }

  /** Sends `picked`; what the device said, or `null` when it was given up meanwhile. */
  async function read(picked: File): Promise<Exclude<SentFile, { cancelled: true }> | null> {
    letGo()
    const mine = turn
    sent.value = 0
    request = send(origin.value, picked, (fraction) => {
      if (mine === turn) sent.value = fraction
    })
    const answer = await request.answer
    return mine !== turn || 'cancelled' in answer ? null : answer
  }

  function refuse(why: ImportProblem) {
    problem.value = why
    phase.value = 'refused'
  }

  async function take(picked: File | undefined) {
    if (!picked || phase.value === 'making') return
    error.value = null
    refusal.value = ''
    told.value = null
    problem.value = null
    file.value = picked
    phase.value = 'reading'
    const answer = await read(picked)
    if (!answer) return
    if ('refused' in answer) {
      refuse(answer.refused)
    } else if (windowApp.value && answer.held.app !== windowApp.value) {
      cancel()
      refusal.value = BELONGS_TO[answer.held.app]()
    } else {
      told.value = answer.held
      phase.value = 'asking'
    }
  }

  /** Sends the same file once more, after a refusal that may pass. */
  function again() {
    void take(file.value ?? undefined)
  }

  /** The computer's own file dialog: `input`'s in a browser tab, the shell's in a desktop window (D501). */
  function choose(input: HTMLInputElement | null) {
    void chooseLocalFile(input, (picked) => void take(picked), (message) => (refusal.value = message))
  }

  /** Cancel, in every phase. */
  function cancel() {
    letGo()
    file.value = null
    told.value = null
    phase.value = 'reading'
  }

  /** Import. The file is sent again first when the device doesn't hold it any more (D3257). */
  async function importAs(fields: NewDocumentFields) {
    if (phase.value !== 'asking') return
    phase.value = 'making'
    error.value = null
    let made: MadeDocument | null = request?.isHeld() ? await makeOfHeld(fields) : 'import_gone'
    if (made === 'import_gone') made = (await readAgain()) ? await makeOfHeld(fields) : null
    if (made === null) return
    if (made === 'made') {
      cancel()
      return
    }
    askAgain(made === 'import_gone' ? notRead() : made)
  }

  /** What came of asking for the document; `null` when the person gave it up meanwhile. */
  async function makeOfHeld(fields: NewDocumentFields): Promise<MadeDocument | null> {
    const mine = turn
    const made = await make(told.value?.import ?? '', fields)
    return mine === turn ? made : null
  }

  /** Whether the device holds the file again, and says of it what the person has read. */
  async function readAgain(): Promise<boolean> {
    const [picked, before] = [file.value, told.value]
    if (!picked || !before) return false
    const answer = await read(picked)
    if (!answer) return false
    if ('refused' in answer) {
      if (answer.refused.error === 'interrupted') askAgain(notRead())
      else refuse(answer.refused)
      return false
    }
    told.value = answer.held
    if (sameReport(answer.held, before)) return true
    askAgain({ words: t('The file has changed since you picked it. Read again what won’t come along, then press Import.'), ofPassword: false })
    return false
  }

  function askAgain(why: ImportError) {
    error.value = why
    phase.value = 'asking'
  }

  /** Only a file from the computer lights the page up as a place to drop. */
  function dragOver(event: DragEvent) {
    if (event.dataTransfer?.types.includes('Files')) dragging.value = true
  }

  function dropped(event: DragEvent) {
    dragging.value = false
    void take(event.dataTransfer?.files?.[0])
  }

  function picked(event: Event) {
    const input = event.target as HTMLInputElement
    void take(input.files?.[0])
    input.value = ''
  }

  return { file, phase, sent, told, problem, error, refusal, dragging, takes, accept, take, again, choose, cancel, importAs, dragOver, dropped, picked }
}

function notRead(): ImportError {
  return { words: t('claudia couldn’t read the file again. Check that claudia is running and that the file is still there, then press Import.'), ofPassword: false }
}

/** Whether the person would read the same of both. */
function sameReport(one: FileToImport, other: FileToImport): boolean {
  return one.app === other.app && JSON.stringify(one.losses) === JSON.stringify(other.losses)
}

export type FileImport = ReturnType<typeof useFileImport>
