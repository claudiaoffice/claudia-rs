// A document on its way into a file for another program (D3256, D3259): where the export is, what the file can't hold, and
// when it is saved. Nothing is saved before the person has read what is lost, and Cancel forgets the file in every phase.
import { computed, ref, shallowRef } from 'vue'
import { saveBlob, type Saved } from './download'
import type { ExportFormat } from './export-formats'
import { fileNameOf } from './file-name'
import { translate as t } from './i18n'
import type { FileFormat, FileToSave, Loss } from './protocol-4.generated'
import type { OfficeFiles } from './window-session'

/** Where an export is: the person chooses, the file is being made, she reads what it can't hold, it is being saved, or it is. */
export type ExportPhase = 'choosing' | 'making' | 'telling' | 'saving' | 'saved'

export interface FileExportOptions {
  /** What the document is called. */
  name: () => string
  formats: readonly ExportFormat[]
  session: {
    flush(): Promise<void>
    /** Missing where no device makes files: then only what the window writes is offered. */
    readonly officeFiles?: OfficeFiles
  }
  /** For a test to stand in for the computer. */
  save?: (fileName: string, blob: Blob) => Promise<Saved>
}

export function useFileExport({ name, formats, session, save = saveBlob }: FileExportOptions) {
  const files = session.officeFiles
  const offered = shallowRef(formats.filter(({ writtenBy }) => 'window' in writtenBy || files))
  const chosen = shallowRef<ExportFormat | undefined>(offered.value[0])
  const phase = ref<ExportPhase>('choosing')
  /** What the file can't hold; `null` for a format that doesn't say. */
  const losses = shallowRef<Loss[] | null>(null)
  const size = ref(0)
  /** Why nothing was saved, in words; she can press the same button again. */
  const error = ref('')
  /** Where a desktop window saved it. */
  const savedTo = ref('')
  const fileName = computed(() => fileNameOf(name(), chosen.value?.ending ?? ''))
  /** What the device made last. */
  let last: FileToSave | null = null
  /** The device makes or holds a file for this window. */
  let asked = false
  /** Counts the exports begun and given up: whoever waited sees whether the answer is still wanted. */
  let turn = 0

  function letGo() {
    turn += 1
    if (asked) files?.giveUp()
    asked = false
  }

  /** Back to where the person decides: with what she has read, or to the formats. */
  function decideAgain(why = '') {
    error.value = why
    if (losses.value?.length) phase.value = 'telling'
    else choose()
  }

  function choose() {
    letGo()
    losses.value = null
    phase.value = 'choosing'
  }

  /** Export. */
  async function start() {
    const format = chosen.value
    if (phase.value !== 'choosing' || !format) return
    error.value = ''
    losses.value = null
    phase.value = 'making'
    const { writtenBy } = format
    if ('device' in writtenBy) {
      const made = await make(writtenBy.device)
      if (!made) return
      if (made.losses.length) phase.value = 'telling'
      else await saveMade(made, writtenBy.device)
      return
    }
    const mine = turn
    await session.flush()
    if (mine === turn) await saveAs(writtenBy.window())
  }

  /** The file, made anew; `null` when there is none, which the person was told, or when she gave it up. */
  async function make(format: FileFormat): Promise<FileToSave | null> {
    const mine = turn
    asked = true
    const answer = await files!.make(format)
    if (mine !== turn) return null
    if ('made' in answer) {
      last = answer.made
      losses.value = answer.made.losses
      size.value = answer.made.size
      return answer.made
    }
    asked = false
    if (answer.refused === 'not_built') dropFormat()
    else decideAgain(notSaved())
    return null
  }

  /** This claudia doesn't write the chosen format after all: it is offered no more. */
  function dropFormat() {
    offered.value = offered.value.filter((other) => other !== chosen.value)
    chosen.value = offered.value[0]
    losses.value = null
    decideAgain(t('This is not in this build yet.'))
  }

  /** Save, once she has read what is lost. */
  async function saveNow() {
    const writtenBy = chosen.value?.writtenBy
    if (phase.value !== 'telling' || !last || !writtenBy || !('device' in writtenBy)) return
    error.value = ''
    await saveMade(last, writtenBy.device)
  }

  /** Fetches the file and saves it. One that the device has forgotten is made again, once (D3259). */
  async function saveMade(made: FileToSave, format: FileFormat) {
    phase.value = 'saving'
    const mine = turn
    let blob = await files!.fetch(made)
    if (mine !== turn) return
    if (blob === 'forgotten') {
      const again = await make(format)
      if (!again) return
      if (again.losses.length && !sameLosses(again.losses, made.losses)) {
        decideAgain(t('The document has changed since you pressed Export. Read again what won’t be in the file, then press Save.'))
        return
      }
      blob = await files!.fetch(again)
      if (mine !== turn) return
    }
    if (typeof blob === 'string') decideAgain(notSaved())
    else await saveAs(blob)
  }

  async function saveAs(blob: Blob) {
    phase.value = 'saving'
    const mine = turn
    let saved: Saved
    try {
      saved = await save(fileName.value, blob)
    } catch (why) {
      if (mine === turn) decideAgain(t('The file could not be saved: {reason}', { reason: (why as Error).message }))
      return
    }
    if (mine !== turn) return
    if (saved.kind === 'cancelled') {
      decideAgain() // she closed the computer's own dialog
      return
    }
    letGo()
    savedTo.value = saved.kind === 'downloaded' ? '' : saved.path
    size.value = blob.size
    phase.value = 'saved'
  }

  /** Other format…: nothing is saved, and she chooses again. */
  function another() {
    error.value = ''
    choose()
  }

  return { offered, chosen, phase, losses, size, error, savedTo, fileName, start, saveNow, another, cancel: letGo }
}

const notSaved = () => t('Something went wrong, and the file wasn’t saved. Try again.')

/** Whether the person would read the same of both. */
const sameLosses = (one: Loss[], other: Loss[]) => JSON.stringify(one) === JSON.stringify(other)

export type FileExport = ReturnType<typeof useFileExport>
