// The path of the caret through a composes text. The tables are on it as its paragraphs are (D1330, D1331): a table
// hangs from a paragraph and is shown after it, several in the order of their anchors. A table of contents is on it as
// something the caret steps over (D1784). These say where the caret goes when it leaves a table, which table it goes into from
// the words, and where the end of the text is (D1780); the editor does what they say.

/** A paragraph of the text, as far as this path needs it: its id, its length, the tables shown after it, and whether
 *  it is a table of contents, which the caret steps over. */
export interface PathParagraph {
  id: string
  length: number
  tables: readonly string[] // object ids, in the order they are shown
  contents?: boolean
}

/** Where the caret goes: into a table (`first` box, first box of the `lastRow`, the end of the `lastBox`), to a
 *  place in a paragraph, or to a paragraph that is to be made after `after` because the text ends there. */
export type Landing =
  | { kind: 'table'; object: string; where: 'first' | 'lastRow' | 'lastBox' }
  | { kind: 'text'; paragraph: string; offset: number }
  | { kind: 'new'; after: string }

/** Where the caret goes when it leaves the table `object` to `side`. `null` if the table is not on the path. */
export function pastTable(paragraphs: readonly PathParagraph[], object: string, side: 'before' | 'after'): Landing | null {
  const i = paragraphs.findIndex((b) => b.tables.includes(object))
  if (i < 0) return null
  const paragraph = paragraphs[i]!
  const j = paragraph.tables.indexOf(object)
  if (side === 'before') {
    const previous = paragraph.tables[j - 1]
    return previous ? { kind: 'table', object: previous, where: 'lastRow' } : { kind: 'text', paragraph: paragraph.id, offset: paragraph.length }
  }
  const next = paragraph.tables[j + 1]
  if (next) return { kind: 'table', object: next, where: 'first' }
  const following = paragraphs[i + 1]
  return following ? { kind: 'text', paragraph: following.id, offset: 0 } : { kind: 'new', after: paragraph.id }
}

/** The table the down arrow goes into from the last line of `paragraph`, if one hangs from it. */
export function tableBelow(paragraphs: readonly PathParagraph[], paragraph: string): string | null {
  return paragraphs.find((b) => b.id === paragraph)?.tables[0] ?? null
}

/** The table the up arrow (and Backspace at the start) goes into from the first line of `paragraph`: the last one that
 *  hangs from the paragraph before it, if any. */
export function tableAbove(paragraphs: readonly PathParagraph[], paragraph: string): string | null {
  const i = paragraphs.findIndex((b) => b.id === paragraph)
  return i > 0 ? (paragraphs[i - 1]!.tables.at(-1) ?? null) : null
}

/** Where the end of the text is (D1780): after a table or a table of contents that stands last, a paragraph still to
 *  be made; else the end of the last paragraph, also when an object that floats hangs from it. */
export function endOfText(paragraphs: readonly PathParagraph[]): Landing | null {
  const last = paragraphs.at(-1)
  if (!last) return null
  return last.contents || last.tables.length ? { kind: 'new', after: last.id } : { kind: 'text', paragraph: last.id, offset: last.length }
}

/** Where the down or the right arrow goes from the end of `paragraph` when a table of contents that ends the text comes
 *  right after it, and no table hangs from it: past it (D1784). `null` when nothing is to be done: the caret steps over
 *  a table of contents by itself, and goes into a table first. */
export function pastContents(paragraphs: readonly PathParagraph[], paragraph: string): Landing | null {
  const i = paragraphs.findIndex((b) => b.id === paragraph)
  const next = paragraphs[i + 1]
  return i >= 0 && !paragraphs[i]!.tables.length && next?.contents && i + 2 === paragraphs.length ? endOfText(paragraphs) : null
}

/** Where Backspace at the start of `paragraph` goes when a table of contents comes right before it: to the end of the
 *  paragraph before that, joining nothing, as the left arrow does (D1784); to where it is when there is none. `null`
 *  when no table of contents comes right before it. */
export function backPastContents(paragraphs: readonly PathParagraph[], paragraph: string): Landing | null {
  const i = paragraphs.findIndex((b) => b.id === paragraph)
  if (i < 1 || !paragraphs[i - 1]!.contents) return null
  const before = paragraphs.slice(0, i - 1).findLast((b) => !b.contents)
  return before ? { kind: 'text', paragraph: before.id, offset: before.length } : { kind: 'text', paragraph, offset: 0 }
}

/** Where the caret goes back to from the last paragraph, one made after what ended the text (D1331): into the table
 *  before it, or to the end of the words before a table of contents. */
export function beforeLast(paragraphs: readonly PathParagraph[]): Landing | null {
  const last = paragraphs.at(-1)
  const table = last && tableAbove(paragraphs, last.id)
  if (table) return { kind: 'table', object: table, where: 'lastRow' }
  return last ? backPastContents(paragraphs, last.id) : null
}
