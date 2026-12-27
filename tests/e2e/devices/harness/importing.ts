// Picking a file for import as the dialog does (Taiga #1233, D3254), with no browser: the file goes to the device, which
// answers with what will not come along and keeps the answer open for as long as it holds what it read.
import type { HarnessDevice } from './devices.js'
import { ScriptedWindow } from './scripted-window.js'

/** A line of the report on what an import loses. */
export interface ToldLoss {
  kind: string
  effect: string
  count: number
}

/** What the device tells of a file it has read. */
export interface ToldFile {
  import: string
  name: string
  suggested_name: string
  losses: ToldLoss[]
}

/** A file the device holds. */
export interface PickedFile {
  told: ToldFile
  /** Cancel: the page lets go of the answer. */
  cancel: () => void
  /** Import: a window on the new document made of it; `more` is put into its hello. */
  import: (name: string, more?: Record<string, unknown>) => Promise<ScriptedWindow>
}

/** Sends `bytes`, called `name`, to `device`: what it holds then, or the reason it refuses the file. */
export async function pickFile(device: HarnessDevice, name: string, bytes: Uint8Array<ArrayBuffer>): Promise<PickedFile | { refused: string }> {
  const page = new AbortController()
  const answer = await fetch(`${device.url}/api/imports`, {
    method: 'POST',
    headers: { 'x-claudia-name': encodeURIComponent(name) },
    body: bytes,
    signal: page.signal,
  })
  if (!answer.ok) return { refused: ((await answer.json()) as { error: string }).error }
  const told = await firstLine(answer)
  return {
    told,
    cancel: () => { page.abort(); },
    import: async (called, more = {}) => ScriptedWindow.open(device, 'new', `the window on ${called}`, { name: called, import: told.import, ...more }),
  }
}

async function firstLine(answer: Response): Promise<ToldFile> {
  const reader = answer.body?.getReader() as ReadableStreamDefaultReader<Uint8Array> | undefined
  if (!reader) throw new Error('the answer has no body')
  const words = new TextDecoder()
  let said = ''
  while (!said.includes('\n')) {
    const { done, value } = await reader.read()
    if (done) throw new Error(`the answer ended: ${said}`)
    said += words.decode(value, { stream: true })
  }
  return JSON.parse(said.slice(0, said.indexOf('\n'))) as ToldFile
}
