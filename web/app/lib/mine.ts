// Mine and the collections (sheet 10, D443): the documents a person opened before, on any place, and the groups she
// makes of them. Both are hers alone and are kept in this browser (or, later, the shell and the vault): no server
// sees them. An entry names a document by its place (an origin), its app and its id, which together are what
// opens it (D431); a collection holds such names, so one document can be in several collections.

import { safeStorage, type Store } from './storage'

const MINE_KEY = 'claudia.mine'
const COLLECTIONS_KEY = 'claudia.collections'
/** How many documents Mine remembers; the oldest go first. */
export const MOST_MINE = 200

export interface MineEntry {
  origin: string
  app: string
  id: string
  /** When it was last opened here (ISO 8601). */
  opened: string
}

export interface Collection {
  name: string
  /** `keyOf` of each entry, in the order they were added. */
  entries: string[]
}

function read<T>(key: string, check: (value: unknown) => value is T, store: Store): T[] {
  try {
    const parsed: unknown = JSON.parse(store.getItem(key) ?? '[]')
    return Array.isArray(parsed) ? parsed.filter(check) : []
  } catch {
    return [] // not JSON: what cannot be read is no entry
  }
}

function write(key: string, value: unknown, store: Store) {
  store.setItem(key, JSON.stringify(value))
}

function isEntry(value: unknown): value is MineEntry {
  const v = value as MineEntry
  return !!v && typeof v.origin === 'string' && typeof v.app === 'string' && typeof v.id === 'string' && typeof v.opened === 'string'
}

function isCollection(value: unknown): value is Collection {
  const v = value as Collection
  return !!v && typeof v.name === 'string' && Array.isArray(v.entries) && v.entries.every((e) => typeof e === 'string')
}

/** What names one document everywhere: its place, its app and its id. */
export function keyOf(entry: { origin: string; app: string; id: string }): string {
  return `${entry.origin} ${entry.app} ${entry.id}`
}

/** Mine, the most recently opened first. */
export function listMine(store: Store = safeStorage()): MineEntry[] {
  return read(MINE_KEY, isEntry, store).sort((a, b) => b.opened.localeCompare(a.opened))
}

/** `entries` without those of `origin` that its list, `documents`, doesn't have: their file was deleted or put elsewhere, and
 *  nothing could open them. They are only left out, and come back with their file. */
export function withoutMissing(entries: MineEntry[], origin: string, documents: ReadonlyArray<{ id: string; app: string }>): MineEntry[] {
  return entries.filter((entry) => entry.origin !== origin || documents.some((d) => d.id === entry.id && d.app === entry.app))
}

/** Remember that this document was just opened (it moves to the top). */
export function rememberOpened(entry: Omit<MineEntry, 'opened'>, when = new Date().toISOString(), store: Store = safeStorage()): MineEntry[] {
  const key = keyOf(entry)
  const kept = listMine(store).filter((e) => keyOf(e) !== key)
  const next = [{ ...entry, opened: when }, ...kept].slice(0, MOST_MINE)
  write(MINE_KEY, next, store)
  return next
}

/** Take a document off Mine (it stays on its place, and in no collection any more). */
export function forgetMine(key: string, store: Store = safeStorage()): MineEntry[] {
  const next = listMine(store).filter((e) => keyOf(e) !== key)
  write(MINE_KEY, next, store)
  write(COLLECTIONS_KEY, listCollections(store).map((c) => ({ ...c, entries: c.entries.filter((k) => k !== key) })), store)
  return next
}

/** The collections, in the order they were made. */
export function listCollections(store: Store = safeStorage()): Collection[] {
  return read(COLLECTIONS_KEY, isCollection, store)
}

/** Make a collection; a name that is empty or taken (case ignored) makes none. */
export function createCollection(name: string, store: Store = safeStorage()): Collection[] {
  const trimmed = name.trim()
  const all = listCollections(store)
  if (!trimmed || all.some((c) => c.name.toLowerCase() === trimmed.toLowerCase())) return all
  const next = [...all, { name: trimmed, entries: [] }]
  write(COLLECTIONS_KEY, next, store)
  return next
}

/** Put a document into a collection (once) or take it out. */
export function setInCollection(name: string, key: string, inside: boolean, store: Store = safeStorage()): Collection[] {
  const next = listCollections(store).map((c) => {
    if (c.name !== name) return c
    const rest = c.entries.filter((k) => k !== key)
    return { ...c, entries: inside ? [...rest, key] : rest }
  })
  write(COLLECTIONS_KEY, next, store)
  return next
}

/** Remove a collection: only the grouping goes, never a document. */
export function deleteCollection(name: string, store: Store = safeStorage()): Collection[] {
  const next = listCollections(store).filter((c) => c.name !== name)
  write(COLLECTIONS_KEY, next, store)
  return next
}

/** The place, app and id a `keyOf` names; `null` for a key that is not one. */
export function parseKey(key: string): { origin: string; app: string; id: string } | null {
  const [origin, app, id, ...rest] = key.split(' ')
  return origin && app && id && rest.length === 0 ? { origin, app, id } : null
}

/** The documents a collection holds, in the order they were put in. One that is also in Mine says when it was last
 *  opened; one that was put in from a place's list without being opened has `opened: ''`. */
export function entriesOf(collection: Collection, mine: MineEntry[]): MineEntry[] {
  const opened = new Map(mine.map((e) => [keyOf(e), e]))
  return collection.entries.flatMap((key) => {
    const known = opened.get(key)
    if (known) return [known]
    const named = parseKey(key)
    return named ? [{ ...named, opened: '' }] : []
  })
}

/** The collection the front page shows after `clicked` was chosen in the sidebar: choosing the one already shown
 *  leaves it, which is the way back to the whole page (Mine and the place's documents). */
export function nextShown(shown: string | null, clicked: string): string | null {
  return shown === clicked ? null : clicked
}

/** The collection to keep showing: `shown` if it is still there, else none, so the page never shows a collection that
 *  has been removed (here, or in another tab of this browser). */
export function stillShown(shown: string | null, collections: Collection[]): string | null {
  return shown !== null && collections.some((c) => c.name === shown) ? shown : null
}
