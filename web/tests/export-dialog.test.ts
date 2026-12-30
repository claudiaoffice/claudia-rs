// The export dialog (mock 2 of E18.10), board by board, as a person reads it. Clicks and focus are tested in a browser
// (`tests/e2e/devices/export-dialog`).
import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import ExportDialog from '~/components/dialogs/ExportDialog.vue'
import { formatLabel, officeFormatsOf } from '~/lib/export-formats'
import { exportLossLine } from '~/lib/export-loss-words'
import { useFileExport, type FileExport } from '~/lib/file-export'
import { lossLine } from '~/lib/import-loss-words'
import type { App, Loss, LossKind } from '~/lib/protocol-4.generated'
import type { DocumentWindowSession } from '~/lib/window-session'
import { Computer, MADE_UP, ScriptedFiles, WORD, lost, madeOf } from './support/export'

/** The export that the dialog shows: a test brings it to where it wants it. */
const shown = vi.hoisted(() => ({ exporting: null as unknown }))
vi.mock('~/lib/file-export', async (original) => {
  const real = await original<typeof import('~/lib/file-export')>()
  return { ...real, useFileExport: (options: never) => shown.exporting ?? real.useFileExport(options) }
})

function exportOf(losses: Loss[] = [], format = WORD, name = 'Report') {
  shown.exporting = null
  const files = new ScriptedFiles([madeOf(losses)], [new Blob(['x'.repeat(48 * 1024)])])
  return useFileExport({ name: () => name, formats: [format], session: { flush: async () => {}, officeFiles: files }, save: new Computer().save })
}

async function html(exporting: FileExport, app: App = 'composes', name = 'Report'): Promise<string> {
  shown.exporting = exporting
  const session = { state: { doc: 'd-1', name } } as DocumentWindowSession
  return renderToString(createSSRApp({ render: () => h(ExportDialog, { session, app, formats: [] }) }))
}

/** What the dialog says, line by line. */
async function lines(exporting: FileExport, app?: App, name?: string): Promise<string[]> {
  const words = (await html(exporting, app, name)).replace(/<!--[\s\S]*?-->/g, '').replace(/<\/?(b|bdi|q|span)( [^>]*)?>/g, '').replace(/<[^>]+>/g, '\n')
  const said = words.replace(/&#39;/g, '\'').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')
  return said.split('\n').map((line) => line.trim().replace(/\s+/g, ' ')).filter(Boolean)
}

const STAYS = 'The history, the chat and who wrote what stay in claudia.'

describe('the export dialog', () => {
  it('A · says what is saved and what stays, and asks for the format', async () => {
    expect(await lines(exportOf())).toEqual(['Export this document', `This saves the text of Report as it is now. ${STAYS}`, 'Save as', 'Word (.docx)', 'Export', 'Cancel'])
  })

  it('B · says first what won’t be in the file, then what will be changed, before anything is saved', async () => {
    const exporting = exportOf([lost('comment', 'gone', 2), lost('footnote', 'gone'), lost('link', 'changed', 3)])
    await exporting.start()
    expect(await lines(exporting)).toEqual([
      'Export this document', 'Report.docx', 'Word · not saved yet',
      'Won’t be in the file', 'Comments (2)', 'They won’t be in the file.', 'Footnote', 'It won’t be in the file.',
      'Will be changed in the file', 'Links (3)', 'They will be in the file in another form.',
      'Everything else is in the file.', 'Save', 'Other format…', 'Cancel',
    ])
    const drawn = await html(exporting)
    for (const effect of ['gone', 'changed']) expect(drawn).toMatch(new RegExp(`<h3 id="export-${effect}"[\\s\\S]*<ul role="list" aria-labelledby="export-${effect}"`))
    expect(drawn).toMatch(/<button[^>]*aria-describedby="export-report"[^>]*>Save</)
  })

  it('C · says that it is saved, how large it is, and that nothing is missing', async () => {
    const exporting = exportOf()
    await exporting.start()
    expect(await lines(exporting)).toEqual(['Export this document', 'Report.docx', 'Word · 48 kB', 'Saved.', 'Everything in the text is in the file.', 'Done'])
    expect(await html(exporting)).toMatch(/role="status"[^>]*><p[^>]*>Saved\./)
  })

  it('C · says nothing of everything after Save', async () => {
    const exporting = exportOf([lost('comment', 'gone')])
    await exporting.start()
    await exporting.saveNow()
    expect(await lines(exporting)).toEqual(['Export this document', 'Report.docx', 'Word · 48 kB', 'Saved.', 'Done'])
  })

  it('says that the file is made, why it wasn’t saved, and where it is', async () => {
    const exporting = exportOf()
    exporting.phase.value = 'making'
    expect(await lines(exporting)).toContain('Making the file…')
    expect(await html(exporting)).toMatch(/type="submit" aria-disabled="true"/)
    exporting.phase.value = 'choosing'
    exporting.error.value = 'It wasn’t saved.'
    expect(await html(exporting)).toMatch(/role="alert"[^>]*>It wasn’t saved\./)
    exporting.phase.value = 'saved'
    exporting.savedTo.value = '/home/ana/Report.docx'
    expect(await lines(exporting)).toContain('Saved as /home/ana/Report.docx.')
  })

  it('shows a name as text, never as markup', async () => {
    const drawn = await html(exportOf([], WORD, '<i>x</i>'), 'composes', '<i>x</i>')
    expect(drawn).not.toContain('<i>')
  })

  // The next formats (E18.10): one entry in the list, and no change in the dialog.
  it('[must not break: E18.10] shows a format of another app as its entry says', async () => {
    const exporting = exportOf([lost('chart', 'changed', 2)], MADE_UP, 'Talk')
    expect(await lines(exporting, 'creates', 'Talk')).toEqual(['Export this document', `This saves the slides of Talk as they are now. ${STAYS}`, 'Save as', 'Lantern (.lantern)', 'Export', 'Cancel'])
    await exporting.start()
    const told = await lines(exporting, 'creates', 'Talk')
    expect(told.slice(1, 6)).toEqual(['Talk.lantern', 'Lantern · not saved yet', 'Will be changed in the file', 'Charts (2)', 'They will be in the file in another form.'])
    expect(await html(exporting, 'creates')).toContain('aria-label="creates"')
    const all = exportOf([], MADE_UP)
    await all.start()
    expect(await lines(all, 'creates')).toContain('Everything in the slides is in the file.')
  })
})

describe('the formats offered', () => {
  it('are those that this build writes', () => {
    expect(officeFormatsOf('composes').map(formatLabel)).toEqual(['Word (.docx)', 'OpenDocument (.odt)'])
    expect([officeFormatsOf('computes'), officeFormatsOf('creates')]).toEqual([[], []])
  })

  it('are known to no component', () => {
    for (const file of ['dialogs/ExportDialog', 'ui/LossReport', 'document/DocumentFrame']) {
      expect(readFileSync(`app/components/${file}.vue`, 'utf8'), file).not.toMatch(/docx|odt\b|Word\b/)
    }
  })
})

const KINDS = [...readFileSync('app/lib/protocol-4.generated.ts', 'utf8').match(/export type LossKind =([^/]+)/)![1]!.matchAll(/'([^']+)'/g)].map(([, kind]) => kind as LossKind)

describe('the words for a loss in an export', () => {
  it('are there for each kind, gone and changed, one and several, and speak of the file', () => {
    expect(KINDS.length).toBeGreaterThan(20)
    for (const kind of KINDS) {
      for (const effect of ['gone', 'changed'] as const) {
        for (const count of [1, 7]) {
          const { title, hint } = exportLossLine(lost(kind, effect, count))
          expect(`${title} ${hint}`).not.toMatch(/undefined|\{|docx|come along|comes along|claudia/i)
          expect(hint).toMatch(/in the file/)
          expect(hint).not.toBe(lossLine(lost(kind, effect, count)).hint)
        }
      }
    }
  })
})

it('has every word in German', () => {
  const german = JSON.parse(readFileSync('public/i18n/de.json', 'utf8')) as Record<string, string>
  const files = ['lib/export-formats.ts', 'lib/export-loss-words.ts', 'lib/file-export.ts', 'components/dialogs/ExportDialog.vue']
  const words = files.flatMap((file) => [...readFileSync(`app/${file}`, 'utf8').matchAll(/\bt\('([^']+)'/g)].map((found) => found[1] ?? ''))
  expect(words.length).toBeGreaterThan(45)
  expect(words.filter((each) => !german[each])).toEqual([])
})
