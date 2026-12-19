// The text a composes window holds (Taiga #1055, design skeleton §3.1): its paragraphs of text chunks with character
// ids, as `paragraphs` gives them, kept up to date by protocol 4's `text` operations and renamed by `named`. It holds no
// tombstones and no edit not answered yet: `drawn-text.ts` puts those on top. Every function here is pure: it gives a
// new text and leaves the one it was given as it was.
import type { CharId, NamedEvent, StyleId, TextChunk, TextEvent, TextParagraph } from '../protocol-4.generated'
import { scalarsOf } from './text-units'

/** The paragraph break, the character that begins a paragraph (D3045); `text` never holds it, a paragraph does. */
export const PARAGRAPH_BREAK = ' '

/** A paragraph as the window holds it: the parts of protocol 4's `TextParagraph` the cut shows. */
export type WindowParagraph = Pick<TextParagraph, 'id' | 'style' | 'chunks'>

/** What a text chunk says of its characters besides their ids and text: who wrote them, for whom, in which language. */
export type ChunkMarks = Omit<TextChunk, 'series' | 'start' | 'text'>

/** One visible character of the window text, a paragraph break included: its id, the character (one Unicode scalar
 *  value), its chunk's marks, and for a break, its paragraph's style. */
export interface WindowCharacter {
  id: CharId
  ch: string
  marks: ChunkMarks
  style?: StyleId
}

const NO_MARKS: ChunkMarks = { author: null, via: null }

/** The window text and what the device sends no longer fit together: an operation names a character the window does
 *  not hold, or would leave characters before the first paragraph break. The window then asks for the text again. */
export class OutOfStep extends Error {}

/** Whether two character ids name the same character. */
export function sameId(a: CharId | null, b: CharId | null): boolean {
  return a === b || (a !== null && b !== null && a[0] === b[0] && a[1] === b[1])
}

/** The window text of the paragraphs protocol 4 sent. */
export function paragraphsOf(paragraphs: readonly TextParagraph[]): WindowParagraph[] {
  return paragraphs.map((p) => ({ id: p.id, style: p.style, chunks: p.chunks.map((c) => ({ ...c })) }))
}

/** Every visible character of the text in order, each paragraph's break before its characters. */
export function charactersOf(text: readonly WindowParagraph[]): WindowCharacter[] {
  const characters: WindowCharacter[] = []
  for (const paragraph of text) {
    characters.push({ id: paragraph.id, ch: PARAGRAPH_BREAK, marks: NO_MARKS, style: paragraph.style })
    for (const chunk of paragraph.chunks) characters.push(...charactersOfChunk(chunk))
  }
  return characters
}

/** Where the character `id` stands among `characters`; -1 when the window does not hold it. */
export function indexOfId(characters: readonly WindowCharacter[], id: CharId): number {
  return characters.findIndex((c) => sameId(c.id, id))
}

/** The text after one change: its operations applied in order, all of them or, if one does not fit, none (D3127). */
export function applyOperations(text: readonly WindowParagraph[], operations: readonly TextEvent[]): WindowParagraph[] {
  let characters = charactersOf(text)
  for (const operation of operations) characters = applied(characters, operation)
  return textOf(characters)
}

/** The text with the provisional ids of `named`'s series renamed to the ids they became (D3120): nothing drawn
 *  changes. A provisional character of that series that no entry names is out of step. */
export function renamed(text: readonly WindowParagraph[], named: NamedEvent): WindowParagraph[] {
  return textOf(charactersOf(text).map((c) => ({ ...c, id: renamedId(c.id, named) })))
}

/** The id `id` became, by `named`; itself when `named` is about another series. */
export function renamedId(id: CharId, named: NamedEvent): CharId {
  if (id[0] !== named.series) return id
  const entry = named.ids.find((e) => e.from <= id[1] && id[1] < e.from + e.count)
  if (!entry) throw new OutOfStep(`no name for ${id[0]}:${id[1]}`)
  return [entry.to[0], entry.to[1] + id[1] - entry.from]
}

function charactersOfChunk(chunk: TextChunk): WindowCharacter[] {
  const { series, start, text, ...marks } = chunk
  return scalarsOf(text).map((ch, k) => ({ id: [series, start + k], ch, marks }))
}

function applied(characters: WindowCharacter[], operation: TextEvent): WindowCharacter[] {
  switch (operation.op) {
    case 'insert':
      if (operation.after === null) throw new OutOfStep('characters at the head of the text, before its first break')
      return inserted(characters, operation.after, charactersOfChunk(operation.chunk))
    case 'paragraph':
      return inserted(characters, operation.after, [{ id: operation.paragraph, ch: PARAGRAPH_BREAK, marks: NO_MARKS, style: operation.style }])
    case 'delete':
      return operation.char_ranges.reduce(deleted, characters)
    case 'move':
      return moved(characters, operation.first, operation.last, operation.before)
    case 'style':
      return characters.map((c) => (sameId(c.id, operation.paragraph) ? { ...c, style: operation.style } : c))
    case 'languages':
      return characters // the cut shows no language of words
  }
}

function inserted(characters: WindowCharacter[], after: CharId | null, added: WindowCharacter[]): WindowCharacter[] {
  const at = after === null ? 0 : found(characters, after) + 1
  return [...characters.slice(0, at), ...added, ...characters.slice(at)]
}

function deleted(characters: WindowCharacter[], range: { from: CharId; to: CharId }): WindowCharacter[] {
  const from = found(characters, range.from)
  const to = found(characters, range.to)
  if (to < from) throw new OutOfStep('a character range that ends before it starts')
  return [...characters.slice(0, from), ...characters.slice(to + 1)]
}

function moved(characters: WindowCharacter[], first: CharId, last: CharId, before: CharId | null): WindowCharacter[] {
  const start = found(characters, first)
  const end = paragraphEnd(characters, found(characters, last))
  const block = characters.slice(start, end)
  const rest = [...characters.slice(0, start), ...characters.slice(end)]
  const at = before === null ? rest.length : found(rest, before)
  return [...rest.slice(0, at), ...block, ...rest.slice(at)]
}

/** The index after the last character of the paragraph whose break is at `at`. */
function paragraphEnd(characters: readonly WindowCharacter[], at: number): number {
  const next = characters.findIndex((c, i) => i > at && c.ch === PARAGRAPH_BREAK)
  return next < 0 ? characters.length : next
}

function found(characters: readonly WindowCharacter[], id: CharId): number {
  const at = indexOfId(characters, id)
  if (at < 0) throw new OutOfStep(`not in the window text: ${id[0]}:${id[1]}`)
  return at
}

/** The paragraphs of `characters`, consecutive ids of one series and author joined into one chunk. */
function textOf(characters: readonly WindowCharacter[]): WindowParagraph[] {
  if (characters.length > 0 && characters[0]?.ch !== PARAGRAPH_BREAK) throw new OutOfStep('characters before the first break')
  const text: WindowParagraph[] = []
  for (const c of characters) {
    const paragraph = text.at(-1)
    if (c.ch === PARAGRAPH_BREAK) text.push({ id: c.id, style: c.style ?? 'body', chunks: [] })
    else if (paragraph) joined(paragraph.chunks, c)
  }
  return text
}

function joined(chunks: TextChunk[], c: WindowCharacter) {
  const last = chunks.at(-1)
  if (last && last.series === c.id[0] && sameMarks(last, c.marks) && last.start + scalarsOf(last.text).length === c.id[1]) {
    last.text += c.ch
    return
  }
  chunks.push({ series: c.id[0], start: c.id[1], text: c.ch, ...c.marks })
}

function sameMarks(chunk: TextChunk, marks: ChunkMarks): boolean {
  return chunk.author === marks.author && chunk.via === marks.via && (chunk.language ?? null) === (marks.language ?? null)
}
