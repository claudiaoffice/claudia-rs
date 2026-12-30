// The import dialog of the web build on a real `claudia` device, driven as a person drives it (Taiga #1233): a file is picked
// in the browser's own file dialog, and what the dialog says is read by its headings, lists and buttons.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { ROOT, type HarnessDevice } from './devices.js'
import type { HarnessWindow } from './fixtures.js'
import { PASSWORD } from './signing-in.js'

/** A file as the browser's file dialog hands it over. */
export interface FileOnDisk {
  name: string
  mimeType: string
  buffer: Buffer
}

/** The file `path` of `tests/office`, called `name`. */
export function officeFile(path: string, name: string): FileOnDisk {
  return { name, mimeType: 'application/octet-stream', buffer: readFileSync(join(ROOT, 'tests', 'office', path)) }
}

/** The Word file `file`, called `name`. */
export const wordFile = (file: string, name = 'Report.docx') => officeFile(`docx/${file}.docx`, name)

/** The OpenDocument text `file`, called `name`. */
export const odtFile = (file: string, name = 'Letter.odt') => officeFile(`odt/${file}.odt`, name)

/** The names on the front page of `device`. */
export async function listed(device: HarnessDevice): Promise<string[]> {
  const answer = (await (await fetch(`${device.url}/api/docs`)).json()) as { documents: { name: string }[] }
  return answer.documents.map((document) => document.name)
}

export class ImportDialog {
  readonly page: Page
  readonly dialog: Locator

  constructor(readonly window: HarnessWindow) {
    this.page = window.page
    this.dialog = this.page.getByRole('dialog', { name: /Import a file|This file can’t be imported/ })
  }

  /** Opens the front page. */
  static async on(window: HarnessWindow): Promise<ImportDialog> {
    await window.page.goto(`${window.device.url}/`)
    return new ImportDialog(window)
  }

  /** Picks `file` with the front page's button. */
  async pick(file: FileOnDisk): Promise<void> {
    await this.pickWith(this.page.getByRole('button', { name: 'Open a File…' }), file)
  }

  /** Picks `file` in the file dialog that `button` opens. */
  async pickWith(button: Locator, file: FileOnDisk): Promise<void> {
    const chooser = this.page.waitForEvent('filechooser')
    await button.click()
    await (await chooser).setFiles(file)
  }

  /** Drops `file` on the front page. */
  async drop(file: FileOnDisk): Promise<void> {
    const dragged = await this.page.evaluateHandle(({ name, bytes }) => {
      const data = new DataTransfer()
      data.items.add(new File([Uint8Array.from(bytes)], name))
      return data
    }, { name: file.name, bytes: [...file.buffer] })
    const onto = this.page.getByRole('main')
    await onto.dispatchEvent('dragover', { dataTransfer: dragged })
    await onto.dispatchEvent('drop', { dataTransfer: dragged })
  }

  button(name: string): Locator {
    return this.dialog.getByRole('button', { name, exact: true })
  }

  /** The lines of the list under the heading `head`, each as its title and what happens to it. */
  async listOf(head: 'Won’t come along' | 'Comes along changed'): Promise<string[]> {
    const lines = await this.dialog.getByRole('list', { name: head }).getByRole('listitem').allInnerTexts()
    return lines.map((line) => line.split('\n').map((part) => part.trim()).filter(Boolean).join(' | '))
  }

  /** Types who creates the document, and with which password. */
  async fillIn(user = this.window.device.author, password = PASSWORD): Promise<void> {
    await this.dialog.getByLabel('Your name').fill(user)
    await this.dialog.getByRole('textbox', { name: 'Password' }).fill(password)
  }
}
