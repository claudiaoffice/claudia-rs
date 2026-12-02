// Format ▸ Style ▸ Fonts… and the notice on opening (E3.13 slice i, specs/fonts/fonts-in-this-document.feature): what
// the dialog says of each font, its first sentence, the buttons each person gets, and when the notice is shown.
import { describe, expect, it } from 'vitest'
import {
  alwaysKept,
  dismissNotice,
  keptNote,
  printNote,
  megabytes,
  noticeDismissed,
  noticeSentence,
  replaceChoices,
  rowActions,
  sentence,
  serverFamilies,
  shownWith,
  statusOf,
  subtitle,
  usedByLine,
  useWords,
  type FontRow,
  type FontStatus,
} from '../app/lib/fonts-in-document'

function row(family: string, status: FontStatus, more: Partial<FontRow> = {}): FontRow {
  return {
    family,
    status,
    written_with: null,
    here: [],
    stand_in: null,
    shown_with: [],
    screen_only: false,
    problem: null,
    used_by: [{ style: family.toLowerCase(), name: `${family} style`, sets: true, based_on: null }],
    on_server: true,
    stays_on_server: false,
    server_problem: null,
    came_with: null,
    source: null,
    source_size: null,
    windows_family: false,
    ...more,
  }
}
const sets = (name: string) => ({ style: name.toLowerCase(), name, sets: true, based_on: null })
const inherits = (name: string, from: string) => ({ style: name.toLowerCase(), name, sets: false, based_on: from })

// The six example rows of the mock-up (fonts-3-fonts-in-this-document.svg).
const FRAUNCES = row('Fraunces', 'as-written', { used_by: [sets('Title'), sets('Heading 1')] })
const INTER = row('Inter', 'as-written', { used_by: [sets('Body text'), inherits('List', 'Body text'), inherits('Caption', 'Body text')] })
const SOURCE = row('Source Serif 4', 'kept', { used_by: [sets('Quote')], on_server: false })
const LIBERATION = row('Liberation Serif', 'other-version', { used_by: [sets('Endnote')] })
const CALIBRI = row('Calibri', 'stand-in', { stand_in: 'Carlito', used_by: [sets('Table text')] })
const SEGOE = row('Segoe UI', 'missing', { stand_in: 'Inter', used_by: [sets('Footer')] })
const REPORT = [FRAUNCES, INTER, SOURCE, LIBERATION, CALIBRI, SEGOE]
/** What a server limits its documents to (it sends them; these are not the shipped ones, so a hard-coded word shows). */
const LIMITS = { font: 4 * 1024 * 1024, document: 16 * 1024 * 1024 }
const shown = (r: FontRow) => shownWith(r, LIMITS)

describe('the status of a font', () => {
  it('is in words and a sign, never in colour alone', () => {
    expect(statusOf('as-written')).toEqual({ sign: '✓', words: 'As written' })
    expect(statusOf('kept')).toEqual({ sign: '✓', words: 'Kept' })
    expect(statusOf('other-version')).toEqual({ sign: '≠', words: 'Other version' })
    expect(statusOf('stand-in')).toEqual({ sign: '≈', words: 'Stand-in' })
    expect(statusOf('missing')).toEqual({ sign: '✗', words: 'Missing' })
  })

  it('says what the font is shown with, or why it is not', () => {
    expect(shown(FRAUNCES)).toBe('the same file, from the server')
    expect(shown(SOURCE)).toBe('the file kept in this document')
    expect(shown(LIBERATION)).toBe('another file here than the one it was written with')
    expect(shown(CALIBRI)).toBe('Carlito: same widths, same breaks')
    expect(shown(SEGOE)).toBe('Inter: widths differ')
    expect(shown(row('Wingdings', 'missing'))).toBe('nothing here has its widths')
  })

  it('says why a font the document was given is not kept, and that a font of this server stays on it', () => {
    expect(shown(row('Brand', 'missing', { problem: 'forbids-embedding' }))).toBe('nothing here has its widths; not kept: forbids being embedded')
    expect(shown(row('Brand', 'missing', { problem: 'preview-and-print' }))).toContain('may only be shown and printed')
    expect(shown(row('Brand', 'missing', { problem: 'too-large' }))).toContain('too large to keep')
    expect(shown(row('Brand', 'missing', { problem: 'document-full' }))).toContain('the document keeps 16 MB of fonts already')
    expect(shown(row('Brand', 'missing', { problem: 'unreadable' }))).toContain('could not be read')
    expect(shown(row('Brand', 'missing', { problem: 'subsetted' }))).toContain('the file carried only the letters it used, not the whole font')
    expect(shown(row('House', 'as-written', { stays_on_server: true }))).toBe('the same file, from the server; it may only stay on this server')
  })
})

describe('around the list (the mock-up)', () => {
  it('says under the title which document, the file it came from, and whose fonts lay it out', () => {
    expect(subtitle('report', 'report.docx', 'Studio server')).toBe('report · imported from report.docx · laid out with the fonts of Studio server')
    expect(subtitle('report', null, 'Studio server')).toBe('report · laid out with the fonts of Studio server')
  })

  it('says of a kept font when this server does not have it', () => {
    expect(keptNote(SOURCE)).toBe('this server does not have it')
    expect(keptNote({ ...SOURCE, on_server: true })).toBeNull()
    expect(keptNote(FRAUNCES)).toBeNull()
  })

  it('says of a font shown with CFF files only that print uses a stand-in (owner, 2026-11-30)', () => {
    expect(printNote({ ...SOURCE, screen_only: true })).toBe('shown on screen; printed in a stand-in until Claudia can print this kind of font')
    expect(printNote(SOURCE)).toBeNull()
  })

  it('names the fonts kept whatever the checkbox says, and their size', () => {
    expect(alwaysKept(REPORT, 629_146)).toBe('Fonts this server lacks are always kept: Source Serif 4 (0.6 MB, sealed with the document).')
    expect(alwaysKept([FRAUNCES], 0)).toBe('Fonts this server lacks are always kept.')
  })
})

describe('the one sentence first', () => {
  it('counts the fonts that are not as written and names the styles where pages may break differently', () => {
    expect(sentence(REPORT)).toBe(
      '3 of 6 fonts are not as written: Footer (Segoe UI, missing) and Endnote (Liberation Serif, another version) may break differently; Calibri is drawn in Carlito, which has the same widths, so the lines break the same.',
    )
  })

  it('says a same-width stand-in keeps the line breaks even when it is the only one', () => {
    expect(sentence([FRAUNCES, CALIBRI])).toBe('1 of 2 fonts is not as written: Calibri is drawn in Carlito, which has the same widths, so the lines break the same.')
  })

  it('says when every font is as written; a kept font is as written', () => {
    expect(sentence([FRAUNCES, INTER, SOURCE])).toBe('All 3 fonts are as written.')
  })
})

describe('the buttons each person gets', () => {
  it('gives an editor or owner Replace… and Add font… on a missing font, Use this version on another version', () => {
    expect(rowActions(SEGOE, true)).toEqual(['replace', 'add-font'])
    expect(rowActions(LIBERATION, true)).toEqual(['use-this-version'])
    expect(rowActions(FRAUNCES, true)).toEqual([])
  })

  it('gives Add font… on a stand-in and Add to server… on a kept font (slice k)', () => {
    expect(rowActions(CALIBRI, true)).toEqual(['add-font'])
    expect(rowActions(SOURCE, true)).toEqual(['add-to-server'])
  })

  it('gives no Add to server… on a kept font that comes with Windows or Office (D1806, CODE-148)', () => {
    expect(rowActions(row('Calibri', 'kept', { server_problem: 'comes-with-windows' }), true)).toEqual([])
  })

  it('gives a viewer no button at all', () => {
    expect(REPORT.flatMap((r) => rowActions(r, false))).toEqual([])
  })
})

describe('Used by', () => {
  it('names the first styles and counts the rest', () => {
    expect(usedByLine(INTER)).toBe('Body text, List, + 1')
    expect(usedByLine(FRAUNCES)).toBe('Title, Heading 1')
  })

  it('says which style sets the font and which inherit it', () => {
    expect(useWords(INTER.used_by[0]!, 'Inter')).toBe('sets Inter')
    expect(useWords(INTER.used_by[2]!, 'Inter')).toBe('based on Body text')
  })
})

describe('Replace…', () => {
  it('offers the fonts of this server and those the document keeps, saying how close each is', () => {
    expect(replaceChoices(['Arimo', 'Carlito', 'Inter', 'Inter'], REPORT, CALIBRI)).toEqual([
      { family: 'Arimo', where: 'server', sameWidths: false },
      { family: 'Carlito', where: 'server', sameWidths: true },
      { family: 'Inter', where: 'server', sameWidths: false },
      { family: 'Source Serif 4', where: 'document', sameWidths: false },
    ])
  })
})

describe('Replace… lists the fonts of the document’s server', () => {
  it('asks the server the document is on, not the page’s own', async () => {
    const asked: string[] = []
    const get = async (url: RequestInfo | URL) => {
      asked.push(String(url))
      return new Response(JSON.stringify({ fonts: [{ family: 'Inter' }, { family: 'Carlito' }] }))
    }
    expect(await serverFamilies('https://other.example:8443', get as typeof fetch)).toEqual(['Inter', 'Carlito'])
    expect(asked).toEqual(['https://other.example:8443/api/fonts'])
  })

  it('lists nothing when that server does not answer', async () => {
    expect(await serverFamilies('https://other.example', (async () => new Response('no', { status: 404 })) as typeof fetch)).toEqual([])
    expect(await serverFamilies('https://other.example', (async () => Promise.reject(new TypeError('offline'))) as typeof fetch)).toEqual([])
  })
})

describe('the checkbox', () => {
  it('says the cost in megabytes', () => {
    expect(megabytes(2_621_440)).toBe('2.5 MB')
    expect(megabytes(40_000)).toBe('0.1 MB')
  })
})

describe('the notice on opening', () => {
  it('names the fonts that are missing or in another version; a same-width stand-in is quiet', () => {
    expect(noticeSentence(REPORT)).toBe('This document may break differently: Segoe UI is missing and Liberation Serif is another version.')
    expect(noticeSentence([FRAUNCES, CALIBRI])).toBeNull()
  })

  it('stays away once dismissed, for that person and that document only', () => {
    const memory = new Map<string, string>()
    const storage = { getItem: (k: string) => memory.get(k) ?? null, setItem: (k: string, v: string) => void memory.set(k, v) }
    dismissNotice('studio:8443', 'report', 'ann', storage)
    expect(noticeDismissed('studio:8443', 'report', 'ann', storage)).toBe(true)
    expect(noticeDismissed('studio:8443', 'report', 'ben', storage)).toBe(false)
    expect(noticeDismissed('studio:8443', 'other', 'ann', storage)).toBe(false)
  })
})
