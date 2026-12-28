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

/** The Word file `file` of `tests/office/docx`, called `name`. */
export function wordFile(file: string, name = 'Report.docx'): FileOnDisk {
  return { name, mimeType: 'application/octet-stream', buffer: readFileSync(join(ROOT, 'tests', 'office', 'docx', `${file}.docx`)) }
}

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
