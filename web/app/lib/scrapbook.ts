// A person's scrapbook as her window sees it (E16.7): the server's answer (`scrapbook`, D1921), and what the panel
// shows of it. Inbox is every note in no folder of hers; Media every picture note, wherever it is filed (D2101); her
// own folders hold what she filed there. Nothing here talks to the server: the session does (`base-session.ts`).

/** A spot of the document a note is pinned to: an element and, if any, the words (D1108). */
export interface ScrapbookPin {
  element: string
  quote: string | null
}

export interface ScrapbookNote {
  id: string
  kind: 'text' | 'image'
  text: string
  /** When it was made, ISO 8601 UTC. */
  made: string
  /** The id of its picture, for `scrapbook_image`. */
  image: string | null
  /** The folder of hers it is in; `null`: none (the Inbox). */
  folder: string | null
  pins: ScrapbookPin[]
  /** When she last shared a copy of it into the document (D1923), or `null`. */
  shared: string | null
}

export interface ScrapbookFolder {
  id: string
  name: string
}

export interface ScrapbookView {
  notes: ScrapbookNote[]
  folders: ScrapbookFolder[]
}

/** The requests that change a scrapbook; each answers it as it now is. */
export type ScrapbookChange =
  | 'scrapbook_jot'
  | 'scrapbook_add_image'
  | 'scrapbook_edit'
  | 'scrapbook_remove'
  | 'scrapbook_make_folder'
  | 'scrapbook_rename_folder'
  | 'scrapbook_remove_folder'
  | 'scrapbook_file'
  | 'scrapbook_pin'
  | 'scrapbook_unpin'
  | 'scrapbook_mark_shared'

export const EMPTY_SCRAPBOOK: ScrapbookView = { notes: [], folders: [] }

/** What a dragged note carries, its id: a kind of its own, so that a folder knows a note from a file. */
export const NOTE_TYPE = 'application/x-claudia-note'

/** The notes in no folder of hers, newest first. */
export function inbox(book: ScrapbookView): ScrapbookNote[] {
  return newestFirst(book.notes.filter((note) => note.folder === null))
}

/** Every picture note, wherever it is filed, newest first (D2101). */
export function media(book: ScrapbookView): ScrapbookNote[] {
  return newestFirst(book.notes.filter((note) => note.kind === 'image'))
}

/** The notes she filed in `folder`, newest first. */
export function inFolder(book: ScrapbookView, folder: string): ScrapbookNote[] {
  return newestFirst(book.notes.filter((note) => note.folder === folder))
}

/** The notes whose text has all the words of `query`, in any case and order, newest first; all of them for none. */
export function search(book: ScrapbookView, query: string): ScrapbookNote[] {
  const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean)
  const found = book.notes.filter((note) => {
    const text = note.text.toLocaleLowerCase()
    return words.every((word) => text.includes(word))
  })
  return newestFirst(found)
}

/** The first line of a note, as its row shows it: at most `max` characters, cut at a word with "…". */
export function firstWords(text: string, max = 60): string {
  const line = text.trim().split('\n', 1)[0]?.trim() ?? ''
  if (line.length <= max) return line
  const cut = line.slice(0, max)
  const space = cut.lastIndexOf(' ')
  return `${(space > max / 2 ? cut.slice(0, space) : cut).trimEnd()}…`
}

function newestFirst(notes: ScrapbookNote[]): ScrapbookNote[] {
  return [...notes].sort((a, b) => (a.made < b.made ? 1 : a.made > b.made ? -1 : a.id < b.id ? 1 : -1))
}

/** What an app gives the scrapbook panel, for what needs the document: the words selected, a place, sharing a copy. */
export interface ScrapbookHost {
  /** The words selected now as a spot to pin a note to; `null` when nothing is selected. */
  selection(): ScrapbookPin | null
  /** Is this spot still in the document (its element there, its words still in it)? A lost one is kept (D1108). */
  alive(pin: ScrapbookPin): boolean
  /** Where a spot is, in a few words ("¶3", "Inputs!D2", "Slide 4"). */
  label(pin: ScrapbookPin): string
  /** Bring the spot into view and select it. */
  goTo(pin: ScrapbookPin): void
  /** Put a copy of the note where the cursor is, as an ordinary edit (D1923): its text as plain text, its picture as a
   * picture (base64). `false` after saying why not. */
  share(copy: { text: string; picture: string | null }): Promise<boolean>
}

/** A picture's bytes (base64) as an address an `<img>` shows; the type is read from the bytes, as the server keeps
 * only those (D1920). */
export function pictureUrl(base64: string): string {
  const type = base64.startsWith('iVBOR')
    ? 'image/png'
    : base64.startsWith('/9j/')
      ? 'image/jpeg'
      : base64.startsWith('R0lG')
        ? 'image/gif'
        : base64.startsWith('Qk')
          ? 'image/bmp'
          : 'image/svg+xml'
  return `data:${type};base64,${base64}`
}

/** A picture's own size, as the browser reads it from its address; `null` if it cannot be read. */
export function naturalSizeOf(url: string): Promise<{ width: number; height: number } | null> {
  return new Promise((resolve) => {
    const img = new Image()
    img.onload = () => resolve(img.naturalWidth > 0 ? { width: img.naturalWidth, height: img.naturalHeight } : null)
    img.onerror = () => resolve(null)
    img.src = url
  })
}
