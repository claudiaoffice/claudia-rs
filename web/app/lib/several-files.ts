// A document with several files in the working folder (Taiga #1212, D3229): asked about as the person opens it, never before.
// The device names the files and carries the choice out; here are the questions to it and the words.
import { ref, shallowRef, type Ref } from 'vue'
import { translate as t } from './i18n'
import { ago } from './people'

/** One of a document's files, as the device tells of it. */
export interface DocumentFile {
  name: string
  /** When somebody last wrote in it, in seconds since 1970; `null` when it cannot be read. */
  modified: number | null
  /** Whether claudia works on it. */
  in_use: boolean
}

/** What the dialog asks about. */
export interface SeveralFiles {
  /** The working folder, as a person knows it: `Documents/Claudia`. */
  folder: string
  /** The folder in it that the files not chosen are moved to. */
  set_aside: string
  /** The one in use first, then the one changed last. */
  files: DocumentFile[]
}

/** Why a choice was not carried out: the device's own word for it, or `unreachable`. */
export type Refusal = 'changed' | 'open_in_a_window' | 'cannot_be_opened' | 'cannot_be_set_aside' | 'unreachable'

const address = (origin: string, doc: string) => `${origin}/api/docs/${encodeURIComponent(doc)}/files`

/** The files of `doc` in the working folder; `null` when the device does not say. */
export async function filesOf(origin: string, doc: string, fetchImpl: typeof fetch = fetch): Promise<SeveralFiles | null> {
  try {
    const answer = await fetchImpl(address(origin, doc))
    if (!answer.ok) return null
    const said = (await answer.json()) as SeveralFiles | null
    return said && Array.isArray(said.files) ? said : null
  } catch {
    return null
  }
}

/** The files of `doc` when there is something to choose: `null` for one file or none, and when the device does not say, as
 *  opening the document then says why. */
export async function severalFiles(origin: string, doc: string, fetchImpl?: typeof fetch): Promise<SeveralFiles | null> {
  const said = await filesOf(origin, doc, fetchImpl)
  return said && said.files.length > 1 ? said : null
}

/** Goes on with the file called `open`; the others the person was told of are set aside. Why not, or `null` when done. */
export async function goOnWith(origin: string, doc: string, open: string, asked: SeveralFiles, fetchImpl: typeof fetch = fetch): Promise<Refusal | null> {
  const others = asked.files.map((file) => file.name).filter((name) => name !== open)
  try {
    const answer = await fetchImpl(address(origin, doc), {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ open, set_aside: others }),
    })
    if (answer.ok) return null
    const { error } = (await answer.json()) as { error?: Refusal }
    return error && error in REFUSALS ? error : 'cannot_be_opened'
  } catch {
    return 'unreachable'
  }
}

const REFUSALS: Record<Refusal, (of: { name: string; file: string; folder: string }) => string> = {
  changed: () => t('The files have just changed. Look at them again before you choose.'),
  open_in_a_window: ({ name }) => t('“{name}” is open in a window. Close it there first, to go on with another file.', { name }),
  cannot_be_opened: ({ file }) => t('{file} cannot be opened. No file was moved. Choose another one.', { file }),
  cannot_be_set_aside: ({ folder }) => t('Not every file could be moved to the folder “{folder}”. Close other programs that use them, then try again.', { folder }),
  unreachable: () => t('The server cannot be reached.'),
}

/** What the person is told of `refusal`, for the document called `name` and the file `file` they chose. */
export function refusalWords(refusal: Refusal, name: string, file: string, folder: string): string {
  return REFUSALS[refusal]({ name, file, folder })
}

/** Asking the person which file to go on with, before a document is opened; `open` opens it once they have chosen. */
export function useSeveralFiles({ origin, open, fetchImpl }: { origin: Ref<string>; open: () => Promise<void>; fetchImpl?: typeof fetch }) {
  /** What is asked, about the document `id`, called `name`; `null` while nothing is. */
  const question = shallowRef<{ id: string; name: string; asked: SeveralFiles } | null>(null)
  const error = ref('')
  const busy = ref(false)

  /** Whether the document has to be asked about first; the question is then up. */
  async function asks(id: string, name: string): Promise<boolean> {
    const asked = await severalFiles(origin.value, id, fetchImpl)
    error.value = ''
    question.value = asked && { id, name, asked }
    return asked !== null
  }

  /** Goes on with `file`, and opens the document. Files that changed meanwhile are asked about again. */
  async function goOn(file: string): Promise<void> {
    const now = question.value
    if (!now || busy.value) return
    busy.value = true
    error.value = ''
    const refusal = await goOnWith(origin.value, now.id, file, now.asked, fetchImpl)
    const again = refusal === 'changed' ? await severalFiles(origin.value, now.id, fetchImpl) : null
    busy.value = false
    if (question.value !== now) return // cancelled meanwhile
    if (again) question.value = { ...now, asked: again }
    if (refusal && (again || refusal !== 'changed')) {
      error.value = refusalWords(refusal, now.name, file, now.asked.set_aside)
      return
    }
    question.value = null
    await open()
  }

  function cancel(): void {
    question.value = null
  }

  return { question, error, busy, asks, goOn, cancel }
}

/** A file in the list: its name, whether claudia uses it, and when somebody last wrote in it. */
export function fileWords(file: DocumentFile, now = Date.now()): string {
  const { name } = file
  const date = new Date(file.modified === null ? NaN : file.modified * 1000)
  const when = Number.isNaN(date.getTime()) ? '' : ago(date.toISOString(), now) // a time no calendar has is left out
  if (!when) return file.in_use ? t('{name} · in use', { name }) : name
  return file.in_use ? t('{name} · in use, changed {when}', { name, when }) : t('{name} · changed {when}', { name, when })
}
