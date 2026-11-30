// Format ▸ Style ▸ Fonts… and the notice on opening (E3.13 slice i; D1051–D1054): what the dialog and the notice say
// of the fonts a document's styles ask for, from the rows of `fonts_in_document`. Every status is said in words and
// with a sign, never by colour alone (BITV). Pure: the dialog (FontsDialog.vue) and the notice (FontNotice.vue) only
// draw what this says, so the words, the one sentence, the buttons per person and the notice rule are tested here.
import type { ModeStorage } from './ai-mode'
import type { ListedFile, ShownRow } from './document-fonts'
import { languageNow, translate as t } from './i18n'

/** The five words of the glossary, as the server sends them (D1042). */
export type FontStatus = 'as-written' | 'kept' | 'other-version' | 'stand-in' | 'missing'
/** Why a document does not keep a font it was given (D1048, D1049, D1053); `subsetted`: Word embedded only the letters
 *  the file used (the owner's decision of 2026-11-30). */
export type KeepProblem = 'unreadable' | 'forbids-embedding' | 'preview-and-print' | 'too-large' | 'document-full' | 'subsetted'

/** A style that resolves to a font: it sets it, or inherits it from `based_on`. */
export interface FontUse {
  style: string
  name: string
  sets: boolean
  based_on: string | null
}

/** One row of `fonts_in_document`. */
export interface FontRow extends ShownRow {
  status: FontStatus
  written_with: ListedFile[] | null
  here: ListedFile[]
  /** A stand-in's family (same widths), or for a missing font the font of its list it is drawn in (widths differ). */
  stand_in: string | null
  problem: KeepProblem | null
  used_by: FontUse[]
  /** A font of a *This server* collection: never kept in the document (D1041). */
  stays_on_server: boolean
  /** For a kept font the file the document was imported from carried: that file's name (Add to server…'s note). */
  came_with: string | null
}

/** What `fonts_in_document` answers. */
export interface FontsInDocument {
  checked: boolean
  fonts: FontRow[]
  /** "Also keep the fonts this server has": whether it is on, and what turning it on would add, in bytes. */
  keep_server: { on: boolean; cost: number }
}

/** What a person can do on a row: Replace… a missing font, Use this version of another one, Add font… for a font that is
 *  not here, Add to server… for one the document keeps (slice k). */
export type RowAction = 'replace' | 'use-this-version' | 'add-font' | 'add-to-server'

/** The sign and the word of a status. */
export function statusOf(status: FontStatus): { sign: string; words: string } {
  switch (status) {
    case 'as-written':
      return { sign: '✓', words: t('As written') }
    case 'kept':
      return { sign: '✓', words: t('Kept') }
    case 'other-version':
      return { sign: '≠', words: t('Other version') }
    case 'stand-in':
      return { sign: '≈', words: t('Stand-in') }
    case 'missing':
      return { sign: '✗', words: t('Missing') }
  }
}

/** Why a font was not kept, in words. */
export function problemWords(problem: KeepProblem): string {
  switch (problem) {
    case 'unreadable':
      return t('could not be read')
    case 'forbids-embedding':
      return t('forbids being embedded')
    case 'preview-and-print':
      return t('may only be shown and printed')
    case 'too-large':
      return t('too large to keep')
    case 'document-full':
      return t('the document keeps 24 MB of fonts already')
    case 'subsetted':
      return t('the file carried only the letters it used, not the whole font')
  }
}

function shownWords(row: FontRow): string {
  switch (row.status) {
    case 'as-written':
      return row.stays_on_server ? t('the same file, from the server; it may only stay on this server') : t('the same file, from the server')
    case 'kept':
      return t('the file kept in this document')
    case 'other-version':
      return t('another file here than the one it was written with')
    case 'stand-in':
      return t('{font}: same widths, same breaks', { font: row.stand_in ?? '' })
    case 'missing':
      return row.stand_in ? t('{font}: widths differ', { font: row.stand_in }) : t('nothing here has its widths')
  }
}

/** What a font is shown with here, and why the document does not keep it when it was given it. */
export function shownWith(row: FontRow): string {
  const shown = shownWords(row)
  return row.problem ? t('{shown}; not kept: {why}', { shown, why: problemWords(row.problem) }) : shown
}

const notAsWritten = (row: FontRow) => row.status !== 'as-written' && row.status !== 'kept'
/** The fonts by which pages may break differently: the missing ones first, then those in another version. */
const broken = (rows: FontRow[]) => [...rows.filter((r) => r.status === 'missing'), ...rows.filter((r) => r.status === 'other-version')]
const listed = (items: string[]) => new Intl.ListFormat(languageNow(), { style: 'long', type: 'conjunction' }).format(items)
/** The styles that set a font: what a person calls the places where it is used ("Footer"). */
const setters = (row: FontRow) => row.used_by.filter((u) => u.sets).map((u) => u.name)

function whereBroken(row: FontRow): string {
  const vars = { styles: listed(setters(row)), font: row.family }
  return row.status === 'missing' ? t('{styles} ({font}, missing)', vars) : t('{styles} ({font}, another version)', vars)
}

/** The first thing the dialog says: how many fonts are not as written, where pages may break differently (by the
 *  styles that set those fonts), and that a stand-in with the same widths keeps the line breaks. */
export function sentence(rows: FontRow[]): string {
  const off = rows.filter(notAsWritten)
  if (!off.length) return t('All {n} fonts are as written.', { n: rows.length })
  const parts: string[] = []
  const mayBreak = broken(off)
  if (mayBreak.length) parts.push(t('{list} may break differently', { list: listed(mayBreak.map(whereBroken)) }))
  for (const row of off.filter((r) => r.status === 'stand-in')) {
    parts.push(t('{font} is drawn in {stand_in}, which has the same widths, so the lines break the same', { font: row.family, stand_in: row.stand_in ?? '' }))
  }
  const vars = { n: off.length, total: rows.length, said: parts.join('; ') }
  return off.length === 1 ? t('1 of {total} fonts is not as written: {said}.', vars) : t('{n} of {total} fonts are not as written: {said}.', vars)
}

/** The buttons of a row: none for somebody who may only look (no button rather than a greyed one). Add font… and Add
 *  to server… are there for every editor and owner: the server decides who may add to it (D1057). */
export function rowActions(row: FontRow, mayChange: boolean): RowAction[] {
  if (!mayChange) return []
  switch (row.status) {
    case 'missing':
      return ['replace', 'add-font']
    case 'stand-in':
      return ['add-font']
    case 'other-version':
      return ['use-this-version']
    case 'kept':
      return ['add-to-server']
    case 'as-written':
      return []
  }
}

/** How many style names Used by shows before "+ n" (▾ opens the full list in place). */
const SHOWN_STYLES = 2

/** Used by, folded: the first styles and how many more. */
export function usedByLine(row: FontRow): string {
  const names = row.used_by.slice(0, SHOWN_STYLES).map((u) => u.name)
  const rest = row.used_by.length - names.length
  return rest > 0 ? t('{names}, + {n}', { names: names.join(', '), n: rest }) : names.join(', ')
}

/** Whether a style sets the font or inherits it, in the full list of Used by. */
export function useWords(use: FontUse, family: string): string {
  return use.sets ? t('sets {font}', { font: family }) : t('based on {style}', { style: use.based_on ?? '' })
}

/** A font Replace… offers: from the server or kept in this document, and whether it has the widths of the one it
 *  replaces (only a same-width stand-in is known to have them). */
export interface ReplaceChoice {
  family: string
  where: 'server' | 'document'
  sameWidths: boolean
}

/** What Replace… offers for `replacing`: this server's families (`server`, as `GET /api/fonts` lists them), then the
 *  fonts this document keeps, each once and never the font that is replaced. */
export function replaceChoices(server: string[], rows: FontRow[], replacing: FontRow): ReplaceChoice[] {
  const seen = new Set([replacing.family.toLowerCase()])
  const fresh = (family: string) => !seen.has(family.toLowerCase()) && seen.add(family.toLowerCase())
  const same = (family: string) => replacing.status === 'stand-in' && replacing.stand_in === family
  const fromServer = [...server].sort((a, b) => a.localeCompare(b)).filter(fresh)
  const kept = rows.filter((r) => r.status === 'kept').map((r) => r.family).filter(fresh)
  return [
    ...fromServer.map((family) => ({ family, where: 'server' as const, sameWidths: same(family) })),
    ...kept.map((family) => ({ family, where: 'document' as const, sameWidths: same(family) })),
  ]
}

/** A number of bytes as the checkbox says its cost. */
export function megabytes(bytes: number): string {
  return t('{n} MB', { n: Math.max(0.1, Math.round(bytes / 104857.6) / 10).toFixed(1) })
}

/** The notice on opening (it replaces the banner of D1306): only when a page may break differently, a font missing
 *  or in another version; a same-width stand-in is quiet. `null` when there is nothing to say. */
export function noticeSentence(rows: FontRow[]): string | null {
  const fonts = broken(rows).map((r) => (r.status === 'missing' ? t('{font} is missing', { font: r.family }) : t('{font} is another version', { font: r.family })))
  return fonts.length ? t('This document may break differently: {fonts}.', { fonts: listed(fonts) }) : null
}

/** One key per server, document and person: dismissed for one person, another one still sees it. */
function noticeKey(host: string, doc: string, user: string): string {
  return `claudia.fonts-notice.${JSON.stringify([host, doc, user])}`
}

/** Has this person dismissed the notice of this document (in this browser)? */
export function noticeDismissed(host: string, doc: string, user: string, storage: ModeStorage): boolean {
  return storage.getItem(noticeKey(host, doc, user)) === 'dismissed'
}

/** Keep the notice of this document away for this person. */
export function dismissNotice(host: string, doc: string, user: string, storage: ModeStorage): void {
  storage.setItem(noticeKey(host, doc, user), 'dismissed')
}
