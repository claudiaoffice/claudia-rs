// Format ▸ Style ▸ Fonts… and the notice on opening (E3.13 slice i; D1051–D1054): what the dialog and the notice say
// of the fonts a document's styles ask for, from the rows of `fonts_in_document`. Every status is said in words and
// with a sign, never by colour alone (BITV). Pure: the dialog (FontsDialog.vue) and the notice (FontNotice.vue) only
// draw what this says, so the words, the one sentence, the buttons per person and the notice rule are tested here.
import type { ModeStorage } from './ai-mode'
import type { ListedFile, ShownRow } from './document-fonts'
import { languageNow, translate as t } from './i18n'
import { megabytesNumber, sizeWords } from './sizes'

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
  /** Shown with CFF files (`.otf`) only: the screen draws them, print cannot lay them out yet and uses a stand-in. */
  screen_only: boolean
  problem: KeepProblem | null
  used_by: FontUse[]
  /** Whether this server has files of the family (a kept font it lacks says so). */
  on_server: boolean
  /** A font of a *This server* collection: never kept in the document (D1041). */
  stays_on_server: boolean
  /** Why the files the document keeps of it may not go to the server: Windows or Office supplies them (D1806). */
  server_problem: ServerProblem | null
  /** For a kept font the file the document was imported from carried: that file's name (Add to server…'s note). */
  came_with: string | null
  /** The font source a *Stand-in* or *Missing* row's family would be got from, while the server gets open fonts
   *  ("Google Fonts"); `null` on every other row (D1800). */
  source: string | null
  /** How many bytes getting it downloads, with `source`. */
  source_size: number | null
  /** A font source has the family, but a Get may not download it (over 64 MB, or a file over 16 MB): its size. */
  too_large: number | null
  /** A family Windows or Office supplies, which no font source has (D1806). */
  windows_family: boolean
}

/** Why a font a document may keep may not go to the server (D1806). */
export type ServerProblem = 'comes-with-windows'

/** The most a document keeps of fonts, in bytes, as its server says: of one file, and of all together (D1048). */
export interface KeepLimits {
  font: number
  document: number
}

/** What `fonts_in_document` answers. */
export interface FontsInDocument {
  checked: boolean
  fonts: FontRow[]
  /** "Also keep the fonts this server has": whether it is on, what turning it on would add, and what the document
   *  keeps of the fonts its styles ask for, in bytes. */
  keep_server: { on: boolean; cost: number; kept: number }
  /** The file the document was imported from, or `null`. */
  imported_from: string | null
  limits: KeepLimits
  /** Whether the server gets open fonts from font sources now, its limit for them in bytes, and how many one Get all
   *  may get (D1803). */
  getting: GettingOffer
}

/** The answer when the server says nothing (an older one, or a failure): no rows, so no limit is ever said. */
export const NOTHING_CHECKED: FontsInDocument = {
  checked: false,
  fonts: [],
  keep_server: { on: false, cost: 0, kept: 0 },
  imported_from: null,
  limits: { font: 0, document: 0 },
  getting: { on: false, limit: 0, at_once: 0 },
}

/** What the server says of getting fonts (`fonts_in_document`'s `getting`). */
export interface GettingOffer {
  on: boolean
  limit: number
  at_once: number
}

/** What a person can do on a row: Get a font a font source has (slice d), Replace… a missing font, Use this version of
 *  another one, Add font… for a font that is not here, Add to server… for one the document keeps (slice k). */
export type RowAction = 'get' | 'replace' | 'use-this-version' | 'add-font' | 'add-to-server'

/** Everything the dialog says of one status: its sign and word, what a font of it is shown with, and the buttons of its
 *  row for an editor or owner (Add font… and Add to server… are there for every one of them: the server decides who
 *  may add to it, D1057). Words are functions: they are said in the page's language at the time. */
interface StatusLine {
  sign: string
  words: () => string
  shown: (row: FontRow) => string
  actions: readonly RowAction[]
}

const STATUS: Record<FontStatus, StatusLine> = {
  'as-written': {
    sign: '✓',
    words: () => t('As written'),
    shown: (row) => (row.stays_on_server ? t('the same file, from the server; it may only stay on this server') : t('the same file, from the server')),
    actions: [],
  },
  kept: { sign: '✓', words: () => t('Kept'), shown: () => t('the file kept in this document'), actions: ['add-to-server'] },
  'other-version': {
    sign: '≠',
    words: () => t('Other version'),
    shown: () => t('another file here than the one it was written with'),
    actions: ['use-this-version'],
  },
  'stand-in': { sign: '≈', words: () => t('Stand-in'), shown: (row) => t('{font}: same widths, same breaks', { font: row.stand_in ?? '' }), actions: ['add-font'] },
  missing: {
    sign: '✗',
    words: () => t('Missing'),
    shown: (row) => (row.stand_in ? t('{font}: widths differ', { font: row.stand_in }) : t('nothing here has its widths')),
    actions: ['replace', 'add-font'],
  },
}

/** The sign and the word of a status. */
export function statusOf(status: FontStatus): { sign: string; words: string } {
  return { sign: STATUS[status].sign, words: STATUS[status].words() }
}

/** Why a font was not kept, in words; `limits` are the server's. */
export function problemWords(problem: KeepProblem, limits: KeepLimits): string {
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
      return t('the document keeps {size} of fonts already', { size: sizeWords(limits.document) })
    case 'subsetted':
      return t('the file carried only the letters it used, not the whole font')
  }
}

/** What a font is shown with here, and why the document does not keep it when it was given it. */
export function shownWith(row: FontRow, limits: KeepLimits): string {
  const shown = STATUS[row.status].shown(row)
  return row.problem ? t('{shown}; not kept: {why}', { shown, why: problemWords(row.problem, limits) }) : shown
}

/** The second line of a kept font this server does not have (the mock-up's "this server does not have it"); `null`
 *  for every other row. */
export function keptNote(row: FontRow): string | null {
  return row.status === 'kept' && !row.on_server ? t('this server does not have it') : null
}

/** What a font with CFF outlines is (owner, 2026-11-30): drawn on screen, printed in a stand-in for now. The same words
 *  in Fonts…, Add font… and Server settings ▸ Fonts (owner, 2026-12-01); `translator` for a page that brings its own. */
export const screenOnlyWords = (translator: typeof t = t): string => {
  const t = translator
  return t('shown on screen; printed in a stand-in until Claudia can print this kind of font')
}

/** Why a font Windows or Office supplies is not added to a server (D1806): the same words in Add font… and Server
 *  settings ▸ Fonts; `translator` for a page that brings its own. */
export const comesWithWindowsWords = (family: string, translator: typeof t = t): string => {
  const t = translator
  return t('{family} comes with Windows or Office; its licence lets it travel inside a document, not onto a server.', { family })
}

/** `words` where they start a line or a sentence: the first letter capitalised, so one translated string serves both
 *  places (owner, 2026-12-01: the CFF words, D1056). */
export const atStart = (words: string): string => words.replace(/\p{L}/u, (letter) => letter.toLocaleUpperCase())

/** The line under a font shown with CFF files only; `null` for every other row. */
export function printNote(row: FontRow): string | null {
  return row.screen_only ? screenOnlyWords() : null
}

const notAsWritten = (row: FontRow) => row.status !== 'as-written' && row.status !== 'kept'
/** The fonts by which pages may break differently: the missing ones first, then those in another version. */
const broken = (rows: FontRow[]) => [...rows.filter((r) => r.status === 'missing'), ...rows.filter((r) => r.status === 'other-version')]
/** "A, B and C", in the page's language. */
export const listed = (items: string[]) => new Intl.ListFormat(languageNow(), { style: 'long', type: 'conjunction' }).format(items)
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

/** The buttons of a row: none for somebody who may only look (no button rather than a greyed one); Get first on a row a
 *  font source has (the server says which, D1800). */
export function rowActions(row: FontRow, mayChange: boolean): RowAction[] {
  if (!mayChange) return []
  const actions = STATUS[row.status].actions.filter((action) => action !== 'add-to-server' || !row.server_problem)
  return row.source ? ['get', ...actions] : actions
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

/** The families the document's server lists (`GET /api/fonts` at `origin`, the server the document is on, which need
 *  not be the page's own: the Open dialog reaches another server the same way); none when it does not answer, and
 *  then a typed name still works. */
export async function serverFamilies(origin: string, get: typeof fetch = fetch): Promise<string[]> {
  try {
    const answer = await get(`${origin}/api/fonts`, { credentials: 'same-origin' })
    const listing = answer.ok ? ((await answer.json()) as { fonts?: { family: string }[] }) : {}
    return (listing.fonts ?? []).map((f) => f.family)
  } catch {
    return []
  }
}

/** The dialog's second line: the document, the file it was imported from, and whose fonts lay it out ("report ·
 *  imported from report.docx · laid out with the fonts of Studio server"). */
export function subtitle(document: string, importedFrom: string | null, server: string): string {
  const imported = importedFrom ? t('imported from {file}', { file: importedFrom }) : ''
  return [document, imported, t('laid out with the fonts of {server}', { server })].filter(Boolean).join(' · ')
}

/** What the checkbox's note says first: the fonts the document keeps whatever the box says, and their size ("Source
 *  Serif 4 (0.6 MB, sealed with the document)"); `bytes` is the server's `keep_server.kept`. */
export function alwaysKept(rows: FontRow[], bytes: number): string {
  const kept = rows.filter((r) => r.status === 'kept').map((r) => r.family)
  if (!kept.length) return t('Fonts this server lacks are always kept.')
  return t('Fonts this server lacks are always kept: {fonts} ({size}, sealed with the document).', { fonts: kept.join(', '), size: sizeWords(bytes) })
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

// ------------------------------------------------------------------------------------------ Get (E3.13 slice d)
const STATES = ['getting', 'waiting', 'done', 'failed'] as const

/** How a Get of a family goes, as the server tells every window of the document (`fonts_getting`, D1802), or
 *  `left-out`: Get all got as many as it may and left this one for the next (D1803). `code` says why one failed:
 *  `unreachable`, `not-expected`, `too-large`, `space-full`, `server-error`, or a code this page does not know. */
export interface FontGetting {
  family: string
  source: string
  state: (typeof STATES)[number] | 'left-out'
  done: number
  total: number
  code?: string
}

/** The payload of `fonts_getting` as this page takes it, checked where it comes in; `null` for anything else. */
export function fontGettingOf(data: unknown): FontGetting | null {
  if (typeof data !== 'object' || data === null) return null
  const d = data as Record<string, unknown>
  const text = (key: string) => typeof d[key] === 'string'
  const count = (key: string) => typeof d[key] === 'number' && Number.isFinite(d[key]) && (d[key] as number) >= 0
  if (!text('family') || !text('source') || !count('done') || !count('total')) return null
  if (!(STATES as readonly unknown[]).includes(d.state) || (d.code !== undefined && !text('code'))) return null
  const { family, source, state, done, total, code } = d as unknown as FontGetting
  return code === undefined ? { family, source, state, done, total } : { family, source, state, done, total, code }
}

/** The accessible name of a row's Get: what it gets and from where. */
export function getName(row: FontRow): string {
  return t('Get {font} from {source}', { font: row.family, source: row.source ?? '' })
}

/** The line under what a row is shown with: where Get gets it ("on Google Fonts"), or that a font source has it but it
 *  is too large to get (edge case 19). */
export function sourceNote(row: FontRow): string | null {
  if (row.source) return t('on {source}', { source: row.source })
  return row.too_large ? t('too large to get from a font source ({size})', { size: sizeWords(row.too_large) }) : null
}

/** Get all, under the sentence (board panel A): the families it gets (at most what the server takes at once), its
 *  label, and the line that says what from where and about how much ("Lato and Lora from Google Fonts · Liberation
 *  Serif from the Liberation fonts · about 2.9 MB"). `null` when fewer than two rows can be got. */
export function getAll(rows: FontRow[], atOnce: number): { families: string[]; label: string; line: string } | null {
  const gettable = rows.filter((r) => r.source).slice(0, atOnce)
  if (gettable.length < 2) return null
  const bySource = new Map<string, string[]>()
  for (const r of gettable) bySource.set(r.source!, [...(bySource.get(r.source!) ?? []), r.family])
  const parts = [...bySource].map(([source, families]) => t('{fonts} from {source}', { fonts: listed(families), source }))
  const size = gettable.reduce((sum, r) => sum + (r.source_size ?? 0), 0)
  parts.push(t('about {size}', { size: sizeWords(size) }))
  return { families: gettable.map((r) => r.family), label: t('Get all {n} from font sources', { n: gettable.length }), line: parts.join(' · ') }
}

/** What a row says while it is got, and after (board panels B and C): progress, waiting for another document, where it
 *  came from, or why it could not be got and that nothing changed; `offer` is what the server says of getting. */
export function gettingWords(getting: FontGetting, offer: GettingOffer): string {
  switch (getting.state) {
    case 'getting':
      return t('Getting… {done} of {total} MB', { done: megabytesNumber(getting.done), total: megabytesNumber(getting.total) })
    case 'waiting':
      return t('Waiting: {font} is being got for another document on this server', { font: getting.family })
    case 'done':
      return t('got from {source} just now', { source: getting.source })
    case 'left-out':
      return t('This document has asked for {n} fonts at once. Get the others in a moment.', { n: offer.at_once })
    case 'failed':
      return failedWords(getting, offer.limit)
  }
}

function failedWords(getting: FontGetting, limit: number): string {
  switch (getting.code) {
    case 'unreachable':
      return t('{source} could not be reached from this server. Nothing changed. Try again later.', { source: getting.source })
    case 'not-expected':
      return t('A file was not the one expected, so it was not used. Nothing changed. Tell an administrator.')
    case 'space-full':
      return t("The server's space for fonts is full ({limit}). Ask an administrator to make room.", { limit: sizeWords(limit) })
    case 'too-large':
      return t('{font} is too large to get from a font source. Nothing changed.', { font: getting.family })
    default:
      return t('{font} could not be got: something went wrong on the server. Nothing changed. Tell an administrator.', { font: getting.family })
  }
}

/** What the dialog's one polite live region says of a Get: the family, then what its row says. */
export function gettingAnnouncement(getting: FontGetting, offer: GettingOffer): string {
  return t('{font}: {said}', { font: getting.family, said: gettingWords(getting, offer) })
}

/** The note under the list (board panel A): the fonts Windows or Office supplies that are not here, which no font source
 *  has; `null` when there are none. */
export function windowsNote(rows: FontRow[]): string | null {
  const fonts = rows.filter((r) => r.windows_family && (r.status === 'stand-in' || r.status === 'missing')).map((r) => r.family)
  if (!fonts.length) return null
  return fonts.length === 1
    ? t("{font} is Microsoft's font: no font source has it, so no Get. Add font… keeps it in this document where its maker allows it.", { font: fonts[0]! })
    : t("{fonts} are Microsoft's fonts: no font source has them, so no Get. Add font… keeps one in this document where its maker allows it.", { fonts: listed(fonts) })
}
