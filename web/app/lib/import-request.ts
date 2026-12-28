// A file on its way into a new document (D3254): `POST /api/imports` answers with one line, what was read of the file, and
// then stays open. The device holds what it read exactly as long, so the request is kept, and dropping it is Cancel.
import type { FileToImport, ImportRefused } from './protocol-4.generated'

/** Why a file can't be imported: the device's reason, or that the file or its answer didn't come through. */
export type ImportProblem = ImportRefused | { error: 'interrupted' | 'failed' }

/** What came of sending a file. */
export type SentFile = { held: FileToImport } | { refused: ImportProblem } | { cancelled: true }

export interface ImportRequest {
  /** Comes as soon as the file was read, while the request goes on. */
  answer: Promise<SentFile>
  /** Whether the device still holds what it read; when not, for whatever reason, the file can be sent again. */
  isHeld: () => boolean
  /** Lets go of the request, and so of what the device holds. */
  abort: () => void
}

const DONE = 4

/** Sends `file` to the claudia device at `origin`, and tells `onProgress` how much of it is there (0 to 1). An
 *  `XMLHttpRequest`, as `fetch` can't tell how far a file is. */
export function sendForImport(
  origin: string,
  file: File,
  onProgress: (fraction: number) => void,
  makeXhr: () => XMLHttpRequest = () => new XMLHttpRequest(),
): ImportRequest {
  const xhr = makeXhr()
  const answer = new Promise<SentFile>((resolve) => {
    xhr.upload.onprogress = (event) => {
      if (event.lengthComputable && event.total > 0) onProgress(event.loaded / event.total)
    }
    // Not `onload`: the answer to a file that can be imported ends only once nothing is held any more. Its later lines
    // say why it ended, which makes no difference here: the file is sent again.
    xhr.onprogress = () => {
      const end = xhr.status === 200 ? xhr.responseText.indexOf('\n') : -1
      if (end >= 0) resolve(heldOf(xhr.responseText.slice(0, end)))
    }
    xhr.onload = () => { resolve({ refused: refusalOf(xhr.status, xhr.responseText) }) }
    xhr.onerror = () => { resolve({ refused: { error: 'interrupted' } }) }
    xhr.onabort = () => { resolve({ cancelled: true }) }
  })
  xhr.open('POST', `${origin}/api/imports`)
  xhr.setRequestHeader('content-type', 'application/octet-stream')
  xhr.setRequestHeader('x-claudia-name', encodeURIComponent(wellFormed(file.name)))
  xhr.send(file)
  return { answer, isHeld: () => xhr.status === 200 && xhr.readyState !== DONE, abort: () => { xhr.abort() } }
}

/** `name` without halves of characters, which some systems allow in a file's name and `encodeURIComponent` throws at. */
function wellFormed(name: string): string {
  return new TextDecoder().decode(new TextEncoder().encode(name))
}

function heldOf(line: string): SentFile {
  const held = parsed(line) as FileToImport | null
  return held?.import ? { held } : { refused: { error: 'failed' } }
}

function refusalOf(status: number, text: string): ImportProblem {
  // 503: the program stops.
  if (status === 503) return { error: 'interrupted' }
  const said = parsed(text) as ImportRefused | null
  return typeof said?.error === 'string' ? said : { error: 'failed' }
}

function parsed(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return null
  }
}
