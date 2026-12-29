// The export dialog of the web build on a real `claudia` device, driven as a person drives it (Taiga #1235): the browser saves
// the file, and what is in it is read from the disk. `DeviceSocket` stands between a page and its device, for what no text can
// do yet: a file that can't hold something.
import { readFileSync } from 'node:fs'
import { inflateRawSync } from 'node:zlib'
import { expect, type Download, type Locator, type Page, type WebSocketRoute } from '@playwright/test'
import type { ComposesWindow } from './composes-window.js'
import type { FileOnDisk } from './import-dialog.js'

/** File ▸ Manage ▸ Export…, by its keys. */
export const EXPORT_KEYS = 'Control+Shift+Alt+KeyX'

export class ExportDialog {
  readonly dialog: Locator
  /** What the browser has saved from this page, in order. */
  readonly downloads: Download[] = []

  private constructor(readonly page: Page) {
    this.dialog = page.getByRole('dialog', { name: 'Export this document' })
    page.on('download', (download) => this.downloads.push(download))
  }

  /** Chooses File ▸ Manage ▸ Export… in `window`. */
  static async on({ window: { page } }: ComposesWindow): Promise<ExportDialog> {
    const opened = new ExportDialog(page)
    await page.getByRole('menuitem', { name: 'File', exact: true }).click()
    await page.getByRole('menuitem', { name: 'Manage' }).click()
    await page.getByRole('menuitem', { name: /^Export…/ }).click()
    await expect(opened.dialog).toBeVisible()
    return opened
  }

  /** Opens it with the keys, right after whatever was typed. */
  static async withKeys({ window: { page } }: ComposesWindow): Promise<ExportDialog> {
    const opened = new ExportDialog(page)
    await page.keyboard.press(EXPORT_KEYS)
    return opened
  }

  button(name: string): Locator {
    return this.dialog.getByRole('button', { name, exact: true })
  }

  /** Presses `button`, and gives the file that the browser saves. */
  async saves(button = 'Export'): Promise<FileOnDisk> {
    const saving = this.page.waitForEvent('download')
    await this.button(button).click()
    return onDisk(await saving)
  }

  /** Picks the format that the list calls `label`. */
  async pickFormat(label: string): Promise<void> {
    await this.dialog.getByLabel('Save as').selectOption({ label })
  }

  /** The lines of the list under the heading `head`, each as its title and what happens to it. */
  async listOf(head: 'Won’t be in the file' | 'Will be changed in the file'): Promise<string[]> {
    const lines = await this.dialog.getByRole('list', { name: head }).getByRole('listitem').allInnerTexts()
    return lines.map((line) => line.split('\n').map((part) => part.trim()).filter(Boolean).join(' | '))
  }
}

export async function onDisk(download: Download): Promise<FileOnDisk> {
  return { name: download.suggestedFilename(), mimeType: 'application/octet-stream', buffer: readFileSync(await download.path()) }
}

/** The parts of a zip file, by their names, unpacked; read from its list of parts at the end. */
export function partsOf({ buffer }: FileOnDisk): Map<string, string> {
  const end = buffer.lastIndexOf('PK\x05\x06', undefined, 'latin1')
  if (end < 0) throw new Error('no zip file')
  const parts = new Map<string, string>()
  let at = buffer.readUInt32LE(end + 16)
  for (let k = 0; k < buffer.readUInt16LE(end + 10); k++) {
    const [method, size, nameSize] = [buffer.readUInt16LE(at + 10), buffer.readUInt32LE(at + 20), buffer.readUInt16LE(at + 28)]
    const name = buffer.toString('utf8', at + 46, at + 46 + nameSize)
    const local = buffer.readUInt32LE(at + 42)
    const from = local + 30 + buffer.readUInt16LE(local + 26) + buffer.readUInt16LE(local + 28)
    const packed = buffer.subarray(from, from + size)
    parts.set(name, (method === 0 ? packed : inflateRawSync(packed)).toString('utf8'))
    at += 46 + nameSize + buffer.readUInt16LE(at + 30) + buffer.readUInt16LE(at + 32)
  }
  return parts
}

/** The paragraphs of a Word file, read by nothing of claudia's; a tab and the end of a line within one are `\t` and `\n`. */
export function wordParagraphs(file: FileOnDisk): string[] {
  const text = partsOf(file).get('word/document.xml') ?? ''
  return [...text.matchAll(/<w:p(?: [^>]*)?(?:\/>|>([\s\S]*?)<\/w:p>)/g)].map(([, inside = '']) =>
    [...inside.matchAll(/<w:t(?: [^>]*)?>([^<]*)<\/w:t>|<w:(tab|br)\/>/g)]
      .map(([, words, sign]) => (sign === 'tab' ? '\t' : sign === 'br' ? '\n' : plain(words ?? '')))
      .join(''),
  )
}

/** The same of an OpenDocument text; several blanks in a row have an element of their own there. */
export function odtParagraphs(file: FileOnDisk): string[] {
  const text = partsOf(file).get('content.xml') ?? ''
  return [...text.matchAll(/<text:p(?: [^>]*?)?(?:\/>|>([\s\S]*?)<\/text:p>)/g)].map(([, inside = '']) =>
    plain(
      inside
        .replace(/<text:s(?: text:c="(\d+)")?\/>/g, (_, count = '1') => ' '.repeat(Number(count)))
        .replace(/<text:tab\/>/g, '\t')
        .replace(/<text:line-break\/>/g, '\n')
        .replace(/<[^>]+>/g, ''),
    ),
  )
}

const plain = (xml: string) => xml.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, '\'').replace(/&amp;/g, '&')

/** A loss, as the device tells of it. */
export interface ToldLoss {
  kind: string
  effect: 'gone' | 'changed'
  count: number
  details: string[]
}

interface Request {
  id: number
  method: string
}

/** Stands between a page and its device, on the document's socket. */
export class DeviceSocket {
  /** What every export of this page can't hold, made up; `null` leaves the device's answer as it is. */
  losses: ToldLoss[] | null = null
  /** How long each answer to an edit takes, in milliseconds, and all that comes after it: the next edits wait in the window. */
  slowEdits = 0
  /** The methods the page asked for, in order. */
  readonly asked: string[] = []
  private device: WebSocketRoute | null = null

  /** Before `page` opens its document. */
  static async of(page: Page): Promise<DeviceSocket> {
    const between = new DeviceSocket()
    await page.routeWebSocket(/\/api\/docs\/.*\/ws/, (socket) => { between.join(socket) })
    return between
  }

  /** The device forgets the file it holds for the page, as it does after half an hour. */
  forgetsTheFile(): void {
    this.device?.send(JSON.stringify({ id: 1_000_000, method: 'cancel_export', params: {} }))
  }

  private join(page: WebSocketRoute): void {
    const device = (this.device = page.connectToServer())
    const waiting = new Map<number, string>()
    page.onMessage((message) => {
      const { id, method } = JSON.parse(String(message)) as Request
      waiting.set(id, method)
      this.asked.push(method)
      device.send(message)
    })
    let sent = Promise.resolve()
    device.onMessage((message) => {
      const frame = JSON.parse(String(message)) as { id?: number; ok?: boolean; result?: object }
      const method = frame.id === undefined ? undefined : waiting.get(frame.id)
      const lossy = method === 'export_office' && frame.ok && this.losses
      const told = lossy ? JSON.stringify({ ...frame, result: { ...frame.result, losses: this.losses } }) : message
      const slow = method === 'replace_text' ? this.slowEdits : 0
      sent = sent.then(async () => {
        if (slow) await new Promise((passed) => setTimeout(passed, slow))
        page.send(told)
      })
    })
  }
}
