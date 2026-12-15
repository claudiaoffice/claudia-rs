// Mine and the collections of the start page (D443, CODE-39): the documents opened before from this browser, the
// collections a person puts them in, and the collection shown. Kept in this browser, never on a server.

import { ref, type Ref } from 'vue'
import { createCollection, deleteCollection, forgetMine, listCollections, listMine, nextShown, parseKey, rememberOpened, setInCollection, stillShown, type MineEntry } from './mine'
import type { Store } from './storage'

/** What a dragged document carries: its key in Mine and in the collections. */
const DOC_TYPE = 'application/x-claudia-document'

export interface CollectionsOptions {
  /** The app of the desktop window this page is in: it counts only its own documents. `null` in a browser tab. */
  windowApp: Ref<string | null>
  /** Where Mine and the collections are kept; the browser's own storage when not given. */
  store?: Store
}

export function useCollections({ windowApp, store }: CollectionsOptions) {
  const mine = ref<MineEntry[]>(listMine(store))
  const collections = ref(listCollections(store))
  /** The collection shown instead of all documents, if any. */
  const shown = ref<string | null>(null)
  /** The row whose bookmark menu is open ("mine <key>" or "place <key>": the same document can be a row in both lists,
   * and only the one clicked opens). */
  const menuFor = ref<string | null>(null)

  function remember(entry: Omit<MineEntry, 'opened'>) {
    mine.value = rememberOpened(entry, undefined, store)
  }

  /** Take a document off Mine, and out of every collection. */
  function forget(key: string) {
    mine.value = forgetMine(key, store)
    collections.value = listCollections(store)
  }

  /** A new collection; a name left blank makes none. */
  function make(name: string) {
    if (name.trim()) collections.value = createCollection(name.trim(), store)
  }

  function drop(name: string) {
    collections.value = deleteCollection(name, store)
    shown.value = stillShown(shown.value, collections.value)
  }

  function show(name: string) {
    shown.value = nextShown(shown.value, name)
  }

  function isIn(name: string, key: string): boolean {
    return collections.value.find((c) => c.name === name)?.entries.includes(key) ?? false
  }

  function setIn(name: string, key: string, inside: boolean) {
    collections.value = setInCollection(name, key, inside, store)
  }

  function toggle(name: string, key: string) {
    setIn(name, key, !isIn(name, key))
  }

  /** Open the bookmark menu of a row, or close it; says whether it is open now. */
  function toggleMenu(row: string): boolean {
    menuFor.value = menuFor.value === row ? null : row
    return menuFor.value !== null
  }

  function closeMenu() {
    menuFor.value = null
  }

  /** A new collection from a row's menu, with that row's document in it. */
  function newWith(key: string, typed: string) {
    const name = typed.trim()
    if (!name) return
    collections.value = createCollection(name, store)
    const made = collections.value.find((c) => c.name.toLowerCase() === name.toLowerCase())
    if (made && !isIn(made.name, key)) toggle(made.name, key)
  }

  /** Dragging a document onto a collection puts it in (the bookmark menu does the same from the keyboard). */
  function dragStart(event: DragEvent, key: string) {
    event.dataTransfer?.setData(DOC_TYPE, key)
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'link'
  }

  function dropOn(name: string, event: DragEvent) {
    const key = event.dataTransfer?.getData(DOC_TYPE)
    if (key && !isIn(name, key)) toggle(name, key)
  }

  /** How many documents of a collection this page shows (a desktop window: only its app's). */
  function countIn(entries: string[]): number {
    const own = windowApp.value
    return own ? entries.filter((key) => parseKey(key)?.app === own).length : entries.length
  }

  return {
    mine,
    collections,
    shown,
    menuFor,
    remember,
    forget,
    make,
    drop,
    show,
    isIn,
    setIn,
    toggle,
    toggleMenu,
    closeMenu,
    newWith,
    dragStart,
    dropOn,
    countIn,
  }
}

export type Collections = ReturnType<typeof useCollections>
