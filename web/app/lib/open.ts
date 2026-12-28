// Opening a document: which app it belongs to decides which session shows it, and only the server knows.
import type { SessionOptions } from './base-session'
import type { LinkLike, UntypedCall } from './protocol'
import { parseNotes, type Span } from './notes-markdown'
import { ProtocolError } from './protocol'
import { isApp } from './shell-bridge'
import { Session } from './session'
import { SlideSession } from './slide-session'
import { TextSession } from './text-session'
import { DeviceComposesSession } from './protocol-4/device-composes-session'

import { translate as t } from './i18n'
/** What a window shows a document with; a claudia device's texts are on protocol 4. */
export type AnySession = ServerSession | DeviceComposesSession
/** The sessions on protocol 3. */
export type ServerSession = Session | TextSession | SlideSession

/** What `/api/docs` answers: the app this server serves (`null` on a server of several, D430), the apps it hosts,
 *  and the documents of all of them. */
/** What the front page begins with once a document is left. */
export interface LeaveOptions {
  /** File ▸ New: with the name of a new document. */
  startFresh?: boolean
  /** With this document chosen, by its id, which has just come from another device: its one-time code is asked for. */
  choose?: string
}

export interface ServerListing {
  app?: string | null
  apps?: string[]
  documents?: { app?: string }[]
  /** What the files are called that an older version of claudia made: a claudia device can't open them. */
  made_by_older_version?: unknown
}

/** One document as `/api/docs` lists it. */
export interface Listed {
  id: string
  app: string
  /** What the document is called, on a claudia device, whose ids nobody types (D3097); empty when it has no name. */
  name?: string
  modified: string
  online: number
  /** What the owner said the document is about (Markdown), plain in the file: anybody who can list can read it. An
   *  older server says nothing. */
  description?: string
  tags?: string[]
}

export interface DocsListing {
  app: string
  /** The apps the server hosts, in its order; an older server that does not say hosts the one `app`. */
  apps: string[]
  documents: Listed[]
  /** The names of the documents an older version of claudia made, which this one can't open. */
  madeByOlderVersion: string[]
}

/**
 * Ask a server's `/api/docs` for its document list, for the Open dialog (UX-12).
 *
 * Boiled down to two shapes on purpose: either the listing, or a message fit to show in place of it
 * (`OpenDialog.vue`'s `listError`) — never anything the page would have to guess the meaning of. The bug this
 * replaces treated every answer but a 404 as success and assigned `said.documents` straight into a `ref<Listed[]>`:
 * fine while a server had nothing to say but "here are your documents", but a server that refuses the request
 * (401, needing its access secret; 403; a proxy's own error page) answers with something that has no `documents`
 * array, and the dialog crashed reading `.length` off `undefined` — the whole page went blank, not just the one
 * document a person was looking for.
 */
export async function fetchDocsListing(origin: string, fetchImpl: typeof fetch = fetch): Promise<DocsListing | { error: string }> {
  let response: Response
  try {
    response = await fetchImpl(`${origin}/api/docs`)
  } catch {
    return { error: t('The server cannot be reached.') }
  }
  if (response.status === 404) return { error: t('This server does not list its documents. Type the name of yours.') }
  let body: unknown = null
  try {
    body = await response.json()
  } catch {
    /* an empty or non-JSON body: `body` stays null, which becomes a generic error below either way */
  }
  if (!response.ok) {
    const detail = (body as { detail?: unknown } | null)?.detail
    return { error: typeof detail === 'string' ? detail : t('The server answered with an error ({status}).', { status: response.status }) }
  }
  const said = body as ServerListing | null
  if (!said || !Array.isArray(said.documents)) return { error: t('The server did not answer with a document list.') }
  const apps = Array.isArray(said.apps) ? said.apps.filter((a): a is string => typeof a === 'string') : said.app ? [said.app] : []
  const older = Array.isArray(said.made_by_older_version) ? said.made_by_older_version.filter((name): name is string => typeof name === 'string') : []
  return { app: said.app ?? '', apps, documents: (said.documents as DeviceListed[]).map(withDate), madeByOlderVersion: older }
}

/** A document as a server lists it. A claudia device tells when it changed in seconds since 1970, and `null` when it
 *  does not know yet (D3099). */
type DeviceListed = Omit<Listed, 'modified'> & { modified: string | number | null }

/** `document` as the page lists it: `modified` is empty when it is not known, or no date, as another device's clock
 *  may be far off. */
function withDate(document: DeviceListed): Listed {
  const { modified } = document
  if (typeof modified === 'string') return { ...document, modified }
  const date = new Date(modified === null ? NaN : modified * 1000)
  return { ...document, modified: Number.isNaN(date.getTime()) ? '' : date.toISOString() }
}

/**
 * Which app a server serves, for the page that greets somebody before any document is open.
 *
 * The server says so itself and always has. Reading it only off the first listed document — as this page did —
 * means an empty server looks like whatever the fallback is, which is how three servers started side by side all
 * greeted their visitors as computes. The document stays as a second source for an older server that does not say.
 * `addressed`, the app the page's address names (`appOfAddress`), is the third, for a server whose list
 * could not be read.
 */
export function appOfServer(said: ServerListing | null | undefined, addressed = ''): string {
  return said?.app || said?.documents?.[0]?.app || addressed || 'claudia'
}

/** The app that the address names (`?app=composes`, as `./start.sh composes` opens it, D433), or '' when it names none
 * or one that does not exist. A server of several apps then starts a new document as that app (D1681). */
export function appOfAddress(search: string): string {
  const app = new URLSearchParams(search).get('app')
  return isApp(app) ? app : ''
}

/** Connect, and give back the session of the document's app, loaded and open. A refused handshake is thrown. */
export async function openSession(makeLink: () => LinkLike, options: SessionOptions = {}): Promise<ServerSession> {
  const probe = makeLink()
  const welcome = await probe.connect()
  probe.close()
  const session: ServerSession =
    welcome.app === 'composes'
      ? new TextSession(makeLink, options)
      : welcome.app === 'creates'
        ? new SlideSession(makeLink, options)
        : new Session(makeLink, options)
  session.justCreated = welcome.created === true
  try {
    await session.open()
  } catch (error) {
    session.close()
    throw error
  }
  return session
}

/** Whether the composes window shows it. */
export const isText = (session: AnySession): session is TextSession | DeviceComposesSession => session instanceof TextSession || session instanceof DeviceComposesSession
export const isSlides = (session: AnySession): session is SlideSession => session instanceof SlideSession

/** The documents whose id, name, tags or description hold every word of `query` (case and accents ignored), of `app` if one
 *  is given. The contents are sealed, so what the manifest says in the open is all there is to search (D431, D103). */
export function filterListed<T extends { id: string; app: string; name?: string; description?: string; tags?: string[] }>(
  documents: T[],
  query: string,
  app = '',
): T[] {
  const words = fold(query).split(/\s+/).filter(Boolean)
  return documents.filter((d) => {
    if (app && d.app !== app) return false
    const text = fold([d.id, d.name ?? '', d.description ?? '', ...(d.tags ?? [])].join('\n'))
    return words.every((w) => text.includes(w))
  })
}

/** The documents that carry `tag` (all of them for an empty one). */
export function filterByTag<T extends { tags?: string[] }>(documents: T[], tag: string): T[] {
  const wanted = tag.trim().toLowerCase()
  return wanted ? documents.filter((d) => d.tags?.includes(wanted)) : documents
}

/** Every tag used on a place and in how many documents: the most used first, then alphabetically. */
export function tagCounts(documents: { tags?: string[] }[]): { tag: string; count: number }[] {
  const counts = new Map<string, number>()
  for (const d of documents) for (const tag of d.tags ?? []) counts.set(tag, (counts.get(tag) ?? 0) + 1)
  return [...counts].map(([tag, count]) => ({ tag, count })).sort((a, b) => b.count - a.count || a.tag.localeCompare(b.tag))
}

/** The tags a person typed, as the server keeps them: split at commas, trimmed, lower case, no empty one, no repeat. */
export function tagsFromText(text: string): string[] {
  const seen = new Set<string>()
  for (const part of text.split(',')) {
    const tag = part.trim().replace(/\s+/g, ' ').toLowerCase()
    if (tag) seen.add(tag)
  }
  return [...seen]
}

/** Most tags a document has, and most characters of one: what the server keeps (`claudia_document_file.MAX_TAGS`, `MAX_TAG`). */
export const MAX_TAGS = 10
export const MAX_TAG = 30
export const MAX_DESCRIPTION = 2000

/** `typed` added to `tags`: all of its tags at once (it may hold several, split by commas), none twice, at most ten, none
 *  longer than thirty characters. What was left out is said in `problem`, a sentence for the person ('' if nothing). */
export function addTags(tags: string[], typed: string): { tags: string[]; problem: string } {
  const result = [...tags]
  let problem = ''
  for (const tag of tagsFromText(typed)) {
    if (result.includes(tag)) continue
    if (result.length >= MAX_TAGS) {
      problem = t('A document has at most {count} tags.', { count: MAX_TAGS })
      break
    }
    if (tag.length > MAX_TAG) {
      problem = t('A tag has at most {count} characters.', { count: MAX_TAG })
      continue
    }
    result.push(tag)
  }
  return { tags: result, problem }
}

/** The tags of the place to suggest for what is being typed: those that start with it and are not taken yet. */
export function tagChoices(counts: { tag: string; count: number }[], typed: string, taken: string[]) {
  const start = fold(typed.trim())
  return counts.filter((c) => !taken.includes(c.tag) && fold(c.tag).startsWith(start))
}

/** The one line a list shows of a description: its first line, with the inline Markdown read as looks. It is never
 *  HTML (the same small reader as the speaker notes, D347): nothing in it can put markup, a picture or a script on
 *  anybody's screen, and a link shows its words but is not something to click in a list. */
export function summaryOf(description: string | undefined): Span[] {
  const first = parseNotes(description ?? '').find((line) => !line.blank)
  return first ? first.spans : []
}

/** Change the description and tags of a document without opening it: connect as its owner (the link is made with the
 *  owner's name and password), ask, and let go. Gives what the server kept, or a sentence for the person. */
export function saveDetails(
  makeLink: () => LinkLike,
  password: string,
  description: string,
  tags: string[],
): Promise<{ description: string; tags: string[] } | { error: string }> {
  return askOnce(makeLink, 'set_details', { password, description, tags })
}

/** Delete a document from the server for good, from the front page (D1608): an owner's own password confirms it. */
export function deleteFromServer(makeLink: () => LinkLike, password: string): Promise<{ deleted: true } | { error: string }> {
  return askOnce(makeLink, 'delete_document', { password })
}

/** One request to a document that is not open: connect as the person, ask, close. A refusal is the server's sentence. */
async function askOnce<T>(makeLink: () => LinkLike, ...call: UntypedCall): Promise<T | { error: string }> {
  const link = makeLink()
  try {
    await link.connect()
    return await link.request<T>(...call)
  } catch (error) {
    if (error instanceof ProtocolError) return { error: error.message }
    return { error: t('The server cannot be reached.') }
  } finally {
    link.close()
  }
}

function fold(text: string): string {
  return text.normalize('NFKD').replace(/[̀-ͯ]/g, '').toLowerCase()
}

/** What the shell's native menu asks of the start page (sheet 11): the entries the manifest keeps there (`start`). */
export type StartPageAction =
  | { kind: 'choose-file' }
  | { kind: 'find-document' }
  | { kind: 'new-document' }
  | { kind: 'dark'; on: boolean | undefined }
  | { kind: 'language'; tag: string }
  | { kind: 'about' }

/** The start page's own action for a menu entry of the shell, or `null` for one it has nothing to do for. About is on
 * the list because the Windows and macOS clients have no About dialog of their own (CODE-94). */
export function startPageAction(action: string, target?: string): StartPageAction | null {
  if (action === 'file.open-file') return { kind: 'choose-file' }
  if (action === 'file.open') return { kind: 'find-document' }
  if (action === 'file.new') return { kind: 'new-document' }
  if (action === 'help.about') return { kind: 'about' }
  if (action === 'view.dark') return { kind: 'dark', on: target === undefined ? undefined : target === 'on' }
  if (action.startsWith('config.language.')) return { kind: 'language', tag: action.slice('config.language.'.length) }
  return null
}
