// The import dialog (mock 1 of E18.10), board by board, as a person reads it. Clicks and focus are tested in a browser
// (`tests/e2e/devices/import-dialog`).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { createSSRApp, h, reactive } from 'vue'
import { renderToString } from 'vue/server-renderer'
import ImportDialog from '~/components/start/ImportDialog.vue'
import type { FileImport, ImportPhase } from '~/lib/file-import'
import { IMPORTED_NOW } from '~/lib/import-formats'
import { lossLine } from '~/lib/import-loss-words'
import { refusalWords } from '~/lib/import-refusals'
import type { ImportProblem } from '~/lib/import-request'
import type { FileToImport, Loss, LossKind } from '~/lib/protocol-4.generated'
import { TWO_FOOTNOTES, toldOf } from './support/import-request'

interface Shown {
  phase: ImportPhase
  told?: FileToImport
  problem?: ImportProblem
  name?: string
  sent?: number
  error?: { words: string; ofPassword: boolean }
}

async function html({ phase, told, problem, name = 'Report.docx', sent = 1, error }: Shown): Promise<string> {
  const imports = reactive({ phase, told: told ?? null, problem: problem ?? null, error: error ?? null, sent, file: { name } })
  return renderToString(createSSRApp({ render: () => h(ImportDialog, { imports: imports as unknown as FileImport & never, user: 'Ana' }) }))
}

/** What the dialog says, line by line. */
async function lines(shown: Shown): Promise<string[]> {
  const words = (await html(shown))
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/<\/?(b|bdi|q|span)( [^>]*)?>/g, '')
    .replace(/<[^>]+>/g, '\n')
    .replace(/&#39;/g, '\'').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&')
  return words.split('\n').map((line) => line.trim().replace(/\s+/g, ' ')).filter(Boolean)
}

const loss = (kind: LossKind, effect: Loss['effect'], count = 1, details: string[] = []): Loss => ({ kind, effect, count, details })
const EVERYONE = (name: string) => `Everyone on this document will see that it came from ${name}.`

describe('the import dialog', () => {
  it('A · says what comes along changed, above the button', async () => {
    expect(await lines({ phase: 'asking', told: toldOf() })).toEqual([
      'Import a file', 'Report.docx', 'Word · 48 kB', 'claudia makes a text of it. Your file stays as it is.', 'Name', 'Your name', 'Password',
      'Comes along changed', 'Footnotes (2)', 'Their words come in as plain paragraphs at the end of the text.',
      'Everything else comes along.', EVERYONE('Report.docx'), 'Import', 'Cancel',
    ])
    expect(await html({ phase: 'asking', told: toldOf() })).toMatch(/value="Report"[^>]*name="import-name"|name="import-name"[^>]*value="Report"/)
  })

  it('B · says first what is gone, then what is changed, as two lists under headings', async () => {
    const losses = [
      loss('comment', 'gone', 3), loss('header-or-footer', 'gone', 2), loss('macro', 'gone'),
      loss('text-look', 'changed', 17), loss('tracked-change', 'changed', 4), loss('table', 'changed'), loss('form-field', 'changed', 2), loss('text-box', 'changed'),
    ]
    const told = toldOf({ name: 'Application.docx', size: 1.2 * 1024 * 1024, losses })
    const said = await lines({ phase: 'asking', told })
    expect(said).toContain('Word · 1.2 MB')
    expect(said.slice(said.indexOf('Won’t come along'), said.indexOf('Everything else comes along.'))).toEqual([
      'Won’t come along',
      'Comments (3)', 'What they say won’t be in the document.',
      'Header and footer', 'The lines on top and at the bottom of every page.',
      'Macros', 'claudia doesn’t take programs from a file.',
      'Comes along changed',
      'The look of the words', 'Bold words, headings and lists come in as plain paragraphs.',
      'Tracked changes (4)', 'The text comes in as if all were accepted.',
      'Table', 'Its words come in as plain text, row by row.',
      'Form fields (2)', 'Their words come in as plain text.',
      'Text box', 'Its words come in after the paragraph it belongs to.',
    ])
    const drawn = await html({ phase: 'asking', told })
    for (const effect of ['gone', 'changed']) {
      expect(drawn).toMatch(new RegExp(`<h3 id="import-${effect}"`))
      expect(drawn).toMatch(new RegExp(`<ul role="list" aria-labelledby="import-${effect}"`))
    }
  })

  it('C · says that everything comes along', async () => {
    const said = await lines({ phase: 'asking', told: toldOf({ name: 'Letter.odt', format: 'odt', losses: [] }) })
    expect(said).toContain('OpenDocument · 48 kB')
    expect(said.slice(-4)).toEqual(['Everything in this file comes along.', EVERYONE('Letter.odt'), 'Import', 'Cancel'])
    expect(said).not.toContain('Everything else comes along.')
  })

  it('D to G · says why a file can’t be imported, and that nothing was made', async () => {
    const refused = (problem: ImportProblem, name?: string) => lines({ phase: 'refused', problem, name })
    expect(await refused({ error: 'password_protected' })).toEqual([
      'This file can’t be imported', 'Report.docx is protected with a password, and claudia can’t open it.',
      'Save it without the password in the program it comes from, then import it again.', 'No document was made.', 'Choose another file…', 'Cancel',
    ])
    expect(await refused({ error: 'damaged' })).toContain('Report.docx is damaged, and claudia can’t read it.')
    expect(await refused({ error: 'too_large' }, 'Archive.docx')).toContain('Archive.docx has more text than claudia can import at once.')
    const holiday = await refused({ error: 'not_this_format', named_as: 'docx', looks_like: 'picture' }, 'Holiday.docx')
    expect(holiday).toContain('Holiday.docx is not a Word file. It is a picture with another name.')
  })

  it('says for every reason what is wrong, what helps, and whether to try again', () => {
    const said = (problem: ImportProblem, name = 'a.docx') => { const { says, then, again } = refusalWords(problem, name); return [says.join(' '), then, again] }
    expect(said({ error: 'file_too_large', most_bytes: 134217728 })[0]).toBe('{name} is too large. claudia imports files of up to 128 MB.')
    expect(said({ error: 'file_too_large' })[0]).toBe('{name} is too large.')
    expect(said({ error: 'unknown_kind' })).toEqual(['{name} is of a kind that claudia can’t import.', 'claudia imports Word and OpenDocument texts here.', false])
    expect(said({ error: 'unknown_kind' }, 'Thesis.claudia')[0]).toBe('{name} is a claudia document already.')
    expect(said({ error: 'not_this_format', named_as: 'odt' })[0]).toBe('{name} is not an OpenDocument file.')
    expect(said({ error: 'not_this_format' })[0]).toBe('{name} is of a kind that claudia can’t import.')
    for (const error of ['took_too_long', 'interrupted', 'failed', 'bad_request'] as const) expect(said({ error })[2]).toBe(true)
    expect(said({ error: 'of a newer version' } as unknown as ImportProblem)).toEqual(said({ error: 'failed' }))
  })

  it('says that a file of another kind can’t be imported, and what it is only where its name says something else', () => {
    const said = (problem: ImportProblem, name: string) => { const { says, then } = refusalWords(problem, name); return [...says, then] }
    const [cant, which] = ['{name} is of a kind that claudia can’t import.', 'claudia imports Word and OpenDocument texts here.']
    expect(said({ error: 'unknown_kind', looks_like: 'spreadsheet' }, 'Prices.ods')).toEqual([cant, which])
    expect(said({ error: 'unknown_kind', looks_like: 'presentation' }, 'Talk.odp')).toEqual([cant, which])
    expect(said({ error: 'unknown_kind', looks_like: 'picture' }, 'Holiday.png')).toEqual([cant, which])
    expect(said({ error: 'unknown_kind', looks_like: 'spreadsheet' }, 'Letter.odt')).toEqual([cant, 'It is a table with another name.', which])
    expect(said({ error: 'unknown_kind', looks_like: 'presentation' }, 'Letter.DOCX')).toEqual([cant, 'It is a presentation with another name.', which])
    expect(said({ error: 'unknown_kind', looks_like: 'picture' }, 'Holiday.ott')).toEqual([cant, 'It is a picture with another name.', which])
  })

  it('says how to save a file that is a single XML file, whatever the format', () => {
    const said = refusalWords({ error: 'single_xml_file', save_as: 'odt' }, 'Letter.fodt')
    expect(said).toEqual({
      says: ['{name} is of a kind that claudia can’t import.'],
      then: 'Save it as .odt in the program it comes from, then import it again.',
      again: false,
    })
  })

  it('offers the files of every format that is imported, templates too', () => {
    expect(IMPORTED_NOW.endings).toBe('.docx,.docm,.dotx,.dotm,.odt,.ott')
    expect(IMPORTED_NOW.toChoose()).toBe('Word and OpenDocument texts, or drop one anywhere on this page.')
  })

  it('offers to try the same file again where that may help', async () => {
    const said = await lines({ phase: 'refused', problem: { error: 'interrupted' } })
    expect(said.slice(-4)).toEqual(['No document was made.', 'Try again', 'Choose another file…', 'Cancel'])
  })

  it('says that it is reading, how far it is, and that it can be cancelled', async () => {
    expect(await lines({ phase: 'reading', sent: 0.4 })).toEqual(['Import a file', 'Reading Report.docx…', 'Cancel'])
    expect(await html({ phase: 'reading', sent: 0.4 })).toMatch(/<progress[^>]*value="40"/)
    expect(await html({ phase: 'reading' })).not.toMatch(/<progress[^>]*value=/)
  })

  it('says that it makes the document, and why it could not', async () => {
    expect(await lines({ phase: 'making', told: toldOf() })).toContain('Making the document…')
    expect(await html({ phase: 'making', told: toldOf() })).toMatch(/<button[^>]*type="submit"[^>]* disabled/)
    const weak = await html({ phase: 'asking', told: toldOf(), error: { words: 'Choose a better one.', ofPassword: true } })
    expect(weak).toMatch(/id="import-error"[^>]*role="alert"[^>]*>Choose a better one\./)
    expect(weak).toMatch(/<input[^>]*name="import-password"[^>]*aria-describedby="import-error"/)
  })

  it('shows the file’s own words as text, never as markup', async () => {
    const told = toldOf({ name: '<i>x</i>.docx', losses: [loss('form-field', 'changed', 5, ['<img src=x>', 'Date', 'Name'])] })
    expect(await html({ phase: 'asking', told })).not.toMatch(/<img|<i>/)
    expect(await lines({ phase: 'asking', told })).toContain('<img src=x>, Date, Name, …')
  })

  // The next formats (E18.10): only entries in the tables of words, and no change in the dialog.
  it('[must not break: E18.10] takes a file of another app and format as it is told of it', async () => {
    const slides = await lines({ phase: 'asking', told: toldOf({ name: 'Talk.odp', app: 'creates', format: 'odt', suggested_name: 'Talk', losses: [loss('chart', 'changed', 2)] }) })
    expect(slides).toEqual([
      'Import a file', 'Talk.odp', 'OpenDocument · 48 kB', 'claudia makes slides of it. Your file stays as it is.', 'Name', 'Your name', 'Password',
      'Comes along changed', 'Charts (2)', 'They come along in another form.', 'Everything else comes along.', EVERYONE('Talk.odp'), 'Import', 'Cancel',
    ])
    expect(await html({ phase: 'asking', told: toldOf({ app: 'computes' }) })).toContain('claudia makes a table of it.')
    expect(await html({ phase: 'asking', told: toldOf({ app: 'computes' }) })).toContain('aria-label="computes"')
  })
})

/** Every kind, as the generated types have them. */
const KINDS = [...readFileSync('app/lib/protocol-4.generated.ts', 'utf8').match(/export type LossKind =([^/]+)/)![1]!.matchAll(/'([^']+)'/g)].map(([, kind]) => kind as LossKind)

describe('the words for a loss', () => {
  it('are there for each kind, gone and changed, one and several, and never a word of a file format', () => {
    expect(KINDS).toHaveLength(25)
    for (const kind of KINDS) {
      for (const effect of ['gone', 'changed'] as const) {
        for (const count of [1, 7]) {
          const { title, hint } = lossLine(loss(kind, effect, count))
          expect(`${title} ${hint}`).not.toMatch(/undefined|\{|xml|docx|smartart|activex|ole\b|field code|section|run\b/i)
          expect(hint).toMatch(/\.$/)
        }
      }
    }
  })

  it('say how many there are, but for what has a count that says nothing', () => {
    const without = KINDS.filter((kind) => !['gone', 'changed'].some((effect) => lossLine(loss(kind, effect as 'gone', 7)).title.includes('(7)')))
    expect(without).toEqual(['header-or-footer', 'macro', 'digital-signature', 'text-look', 'page-layout', 'various-pages', 'unusable-page', 'page-number'])
    expect(lossLine(TWO_FOOTNOTES).title).toBe('Footnotes (2)')
    expect(lossLine(loss('footnote', 'changed')).title).toBe('Footnote')
  })

  it('say of the page what becomes of it', () => {
    expect(lossLine(loss('page-layout', 'changed')).hint).toMatch(/without page breaks, columns, borders and extra room for the binding/)
    expect(lossLine(loss('various-pages', 'changed'))).toMatchObject({ title: 'Pages of several kinds', hint: expect.stringMatching(/^All pages will be alike/) })
    expect(lossLine(loss('unusable-page', 'changed'))).toMatchObject({ title: 'The page', hint: expect.stringMatching(/will be changed to A4 upright, with margins of 2\.5 cm/) })
    expect(lossLine(loss('page-number', 'changed'))).toMatchObject({ title: 'The page numbers', hint: expect.stringMatching(/^They will look different/) })
  })

  it('say that earlier versions kept in the file stay out', () => {
    const hint = 'Only the text as it was last saved comes in.'
    expect(lossLine(loss('earlier-version', 'gone', 2))).toMatchObject({ title: 'Earlier versions (2)', hint })
    expect(lossLine(loss('earlier-version', 'gone'))).toMatchObject({ title: 'Earlier version', hint })
  })

  it('say that a form field, updating text and something unknown can be gone or changed', () => {
    for (const kind of ['form-field', 'updating-field', 'something-unknown'] as const) {
      expect(lossLine(loss(kind, 'gone')).hint).not.toBe(lossLine(loss(kind, 'changed')).hint)
    }
    expect(lossLine(loss('something-unknown', 'gone', 2)).hint).toBe('They won’t be in the document.')
  })
})

it('has every word in German', () => {
  const german = JSON.parse(readFileSync('public/i18n/de.json', 'utf8')) as Record<string, string>
  const files = ['lib/import-formats.ts', 'lib/import-loss-words.ts', 'lib/import-refusals.ts', 'lib/file-import.ts', 'components/start/ImportDialog.vue', 'components/start/ImportForm.vue', 'components/ui/LossReport.vue', 'components/start/ImportRefusal.vue']
  const words = files.flatMap((file) => [...readFileSync(`app/${file}`, 'utf8').matchAll(/\bt\('([^']+)'/g)].map((found) => found[1] ?? ''))
  expect(words.length).toBeGreaterThan(90)
  expect(words.filter((each) => !german[each])).toEqual([])
})
