// A person's scrapbook while her document is open (E16.7): one per session, read once when the document opens, so
// that the panel and the flags in the margin show the same notes, the panel open or not. Only her own: the server
// answers her window alone (D2122), and nothing here is sent to anybody else.
import { reactive } from 'vue'
import type { DocumentWindowSession } from './window-session'
import { EMPTY_SCRAPBOOK, type ScrapbookChange, type ScrapbookPin, type ScrapbookView } from './scrapbook'

export interface ScrapbookStore {
  /** `pinnedTo`: the element whose notes the panel is asked to show (a flag in the margin was clicked); `null` for all. */
  readonly state: { book: ScrapbookView; loaded: boolean; pinnedTo: string | null }
  /** Ask the panel to open on the notes pinned to `element` (a click on its flag); `null` shows all of them again. */
  showPinned(element: string | null): void
  /** Read it (again) from the server. */
  load(): Promise<void>
  /** One change; the answer is the scrapbook as it now is. `false` after the session said why not. */
  change(what: ScrapbookChange, params: Record<string, unknown>): Promise<boolean>
}

const stores = new WeakMap<DocumentWindowSession, ScrapbookStore>()

/** The scrapbook of the person of `session`. */
export function scrapbookOf(session: DocumentWindowSession): ScrapbookStore {
  const known = stores.get(session)
  if (known) return known
  const state = reactive({ book: EMPTY_SCRAPBOOK as ScrapbookView, loaded: false, pinnedTo: null as string | null })
  const store: ScrapbookStore = {
    state,
    showPinned(element) {
      state.pinnedTo = element
    },
    async load() {
      const view = await session.scrapbook()
      if (view === false) return
      state.book = view
      state.loaded = true
    },
    async change(what, params) {
      const view = await session.changeScrapbook(what, params)
      if (view === false) return false
      state.book = view
      state.loaded = true
      return true
    },
  }
  stores.set(session, store)
  return store
}

/** The notes pinned in `element`, by how many: what its flag in the margin says. */
export function pinnedIn(book: ScrapbookView, alive: (pin: ScrapbookPin) => boolean): Map<string, number> {
  const counts = new Map<string, number>()
  for (const note of book.notes) {
    const elements = new Set(note.pins.filter(alive).map((pin) => pin.element))
    for (const element of elements) counts.set(element, (counts.get(element) ?? 0) + 1)
  }
  return counts
}
