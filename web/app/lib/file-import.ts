// A file from the computer on the start page (CODE-39): chosen with Open a File…, dropped on the page, or offered by
// the shell; sent to the server, which holds it until it becomes a document (D440): an Office or OpenDocument file is
// imported into a new one (D438), a Claudia file goes in as it is (D442). A desktop window takes only its own app's
// files (D444).

import { computed, ref, shallowRef, type Ref } from 'vue'
import { translate as t } from './i18n'
import type { ImportPhase } from './import-progress'
import { chooseLocalFile } from './local-files'
import { appOfFileName, openableFor, placeUpload, sendFile, type Upload, type Uploaded } from './open'

export interface FileImportOptions {
  /** The server the file goes to. */
  origin: Ref<string>
  /** The app of the desktop window this page is in; `null` in a browser tab. */
  windowApp: Ref<string | null>
  /** Sending and placing, for a test to stand in for the server. */
  send?: (origin: string, file: File, onProgress: (fraction: number) => void) => Upload
  place?: (origin: string, token: string) => Promise<{ app: string; id: string } | { error: string }>
}

/** Why a desktop window does not open a file of `fileApp` (D444): it names the app the file belongs to. */
function refusalFor(fileApp: string): string {
  const belongs: Record<string, string> = {
    composes: t('This is a text. Open it with Claudia Composes.'),
    computes: t('This is a table. Open it with Claudia Computes.'),
    creates: t('These are slides. Open them with Claudia Creates.'),
  }
  return belongs[fileApp] ?? t('Claudia cannot open this file.')
}

/** What a file's name tells before the server has seen it. */
function guessed(file: File): Uploaded {
  const dot = file.name.lastIndexOf('.')
  return {
    upload: '',
    name: file.name,
    format: dot < 0 ? '' : file.name.slice(dot + 1).toLowerCase(),
    app: appOfFileName(file.name) ?? '',
    size: file.size,
    hosted: true,
    suggested_id: dot < 0 ? file.name : file.name.slice(0, dot),
  }
}

export function useFileImport({ origin, windowApp, send = sendFile, place = placeUpload }: FileImportOptions) {
  /** The file on its way or held by the server; while it is still on its way, what is known from its name. */
  const incoming = shallowRef<Uploaded | null>(null)
  /** Where that file is: sending, waiting for Open, reading, opening (the one bar of sheet 11). */
  const phase = ref<ImportPhase>('sending')
  const sent = ref(0)
  const error = ref('')
  /** A file this page does not take, and why. */
  const refusal = ref('')
  /** A file from the computer is dragged over the page. */
  const dragging = ref(false)
  let upload: Upload | null = null

  /** What the line under Open a File… says the picker takes. */
  const takes = computed(() => {
    const own: Record<string, string> = {
      composes: t('Word, OpenDocument or Claudia texts, or drop one anywhere on this page.'),
      computes: t('Excel, OpenDocument or Claudia tables, or drop one anywhere on this page.'),
      creates: t('PowerPoint, OpenDocument or Claudia slides, or drop one anywhere on this page.'),
    }
    return own[windowApp.value ?? ''] ?? t('Word, Excel, PowerPoint, OpenDocument or Claudia, or drop one anywhere on this page.')
  })
  /** The file types the picker offers. */
  const accept = computed(() => openableFor(windowApp.value))

  async function take(file: File | undefined) {
    if (!file) return
    error.value = ''
    refusal.value = ''
    const own = windowApp.value
    const named = appOfFileName(file.name)
    if (own && named && named !== own) {
      refusal.value = refusalFor(named)
      return
    }
    // The dialog comes at once, with what the name tells; the server's answer fills in the rest.
    incoming.value = guessed(file)
    phase.value = 'sending'
    sent.value = 0
    const sending = send(origin.value, file, (fraction) => {
      sent.value = fraction
    })
    upload = sending
    const answer = await sending.done
    if (upload !== sending) return // given up, or another file was chosen meanwhile
    upload = null
    if ('cancelled' in answer) return
    if ('error' in answer) {
      error.value = answer.error
      return
    }
    if (own && answer.app !== own) {
      incoming.value = null
      refusal.value = refusalFor(answer.app)
      return
    }
    incoming.value = answer
    sent.value = 1
    phase.value = 'sent'
  }

  /** Open a File…: the computer's own file dialog, every type Claudia opens already chosen (sheet 10, B2): `input`'s in
   * a browser tab, the shell's in a desktop window (D501), where the input's may not open at all. */
  function choose(input: HTMLInputElement | null) {
    void chooseLocalFile(input, (file) => void take(file), (message) => (refusal.value = message))
  }

  /** Cancel in the import dialog: stop sending, and forget the file. */
  function cancel() {
    upload?.abort()
    upload = null
    incoming.value = null
    error.value = ''
  }

  /** An Office or OpenDocument file becomes a new document: `create` makes it from the upload and says what went wrong,
   * or '' once it is open. */
  async function importAs(create: (file: Uploaded, onAnswered: () => void) => Promise<string>) {
    const file = incoming.value
    if (!file) return
    error.value = ''
    phase.value = 'reading'
    const failed = await create(file, () => {
      phase.value = 'opening'
    })
    if (failed) {
      error.value = failed
      phase.value = 'sent' // Open again, with whatever is to be changed
    } else incoming.value = null
  }

  /** A Claudia file goes in as it is; the document it became, or `null` when it could not. */
  async function placeIncoming(): Promise<{ app: string; id: string } | null> {
    const file = incoming.value
    if (!file) return null
    phase.value = 'reading'
    const answer = await place(origin.value, file.upload)
    if ('error' in answer) {
      error.value = answer.error
      phase.value = 'sent'
      return null
    }
    incoming.value = null
    return answer
  }

  /** The document here that the file already is: it is opened instead. */
  function existing(): { id: string; app: string } | null {
    const file = incoming.value
    incoming.value = null
    const here = file?.same_document || file?.id
    return file && here ? { id: here, app: file.app } : null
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

  return { incoming, phase, sent, error, refusal, dragging, takes, accept, take, choose, cancel, importAs, placeIncoming, existing, dragOver, dropped, picked }
}

export type FileImport = ReturnType<typeof useFileImport>
