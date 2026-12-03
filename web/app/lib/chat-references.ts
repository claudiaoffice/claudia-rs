// References in the chat (E5.20, D551, D1438): typing `#` lists the named things in sight, and picking one writes a
// reference into the message. A reference keeps the id of the thing and the name it had, written as a link
// `[#Figure 1](thing:o7)`: a reader that knows references shows the thing's current name and can take you to it;
// anything else (an older client, the ai, an export) reads it as the plain words it is. Pure: no component, no
// connection, so every rule has a test.

import type { ObjectKind } from '@claudia/layout'
import { translate as t } from './i18n'

/** What can be named, by what it is: an object's own kind, or the slide, sheet or named range it is. */
export type ThingKind =
  | ObjectKind
  | 'slide'
  | 'sheet'
  | 'range'
  // the paragraphs of a text (D554)
  | 'heading'
  | 'item'
  | 'paragraph'

/** What a thing of each kind is called where it is listed (the `#` of the chat, the Objects here list). */
export function thingKindLabel(kind: ThingKind): string {
  const labels: Record<ThingKind, string> = {
    text: t('Text box'),
    shape: t('Shape'),
    image: t('Picture'),
    chart: t('Chart'),
    container: t('Container'),
    table: t('Table'),
    group: t('Group'),
    slide: t('Slide'),
    sheet: t('Sheet'),
    range: t('Range'),
    heading: t('Heading'),
    item: t('List item'),
    paragraph: t('Paragraph'),
  }
  return labels[kind]
}

/** A thing a reference in the chat can point at. */
export interface Thing {
  id: string
  name: string
  kind: ThingKind
  /** Offered, but without a name yet (a paragraph, D554): picking it names it first (`thingToReference`), and `name`
   * is only what the list shows until then. */
  unnamed?: boolean
}

/** A message, cut into plain text and references. */
export type Segment = { type: 'text'; text: string } | { type: 'reference'; id: string; name: string }

/** The longest name a thing has (the server's `MAX_THING_NAME`). */
export const MAX_NAME = 60
const MAX_LIST = 8

/** What two names are compared by: tidied and in lower case, so that "Figure  1" and "figure 1" are one name. */
export const nameKey = (name: string): string => name.split(/\s+/).filter(Boolean).join(' ').toLowerCase().replace(/ß/g, 'ss')

/** The name a new sheet is offered: `label` ("Sheet" in the person's language) with the first number from 1 that no
 * name in `taken` has. Written without a space, as the first sheet of a workbook is ("Sheet1", as in Excel); every
 * name of the document counts, since sheets, slides, objects and named ranges share one namespace (D550, D552). */
export function freeSheetName(label: string, taken: string[]): string {
  const used = new Set(taken.map(nameKey))
  let number = 1
  while (used.has(nameKey(`${label}${number}`))) number++
  return `${label}${number}`
}

/** A reference, as it is written into a message. `[`, `]` and `\` in the name are escaped. */
export function encodeChatReference(id: string, name: string): string {
  return `[#${name.replace(/[\\[\]]/g, '\\$&')}](thing:${id})`
}

const CHAT_REFERENCE = /\[#((?:\\.|[^\\\]])*)\]\(thing:([^)\s]+)\)/g

/** The message cut into plain text and references, in order. Anything that only looks like a reference stays text. */
export function splitChatReferences(text: string): Segment[] {
  const out: Segment[] = []
  let from = 0
  for (const m of text.matchAll(CHAT_REFERENCE)) {
    if (m.index > from) out.push({ type: 'text', text: text.slice(from, m.index) })
    out.push({ type: 'reference', id: m[2]!, name: m[1]!.replace(/\\(.)/g, '$1') })
    from = m.index + m[0].length
  }
  if (from < text.length || out.length === 0) out.push({ type: 'text', text: text.slice(from) })
  return out
}

/** The ids of the things a message points at, in order. */
export function chatReferenceIds(text: string): string[] {
  return splitChatReferences(text).flatMap((s) => (s.type === 'reference' ? [s.id] : []))
}

/** The message for somebody who cannot see references: each as `#name`, with the thing's current name where `nameOf` knows it
 * and the name it had when written where it does not. */
export function plainChat(text: string, nameOf?: (id: string) => string | undefined): string {
  return splitChatReferences(text)
    .map((s) => (s.type === 'text' ? s.text : `#${nameOf?.(s.id) ?? s.name}`))
    .join('')
}

/** A `#` the caret is behind, which starts a word: where it is and what was typed after it. */
export interface Hash {
  start: number
  query: string
}

/** The open `#…` before `caret`, or `null`: the `#` must start the text or follow a space, no line may break between it
 * and the caret, and what follows it is no longer than a name (names have spaces, so the query may). */
export function hashAt(text: string, caret: number): Hash | null {
  const before = text.slice(0, caret)
  const start = before.lastIndexOf('#')
  if (start < 0) return null
  if (start > 0 && !/\s/.test(before[start - 1]!)) return null
  const query = before.slice(start + 1)
  if (query.includes('\n') || query.length > MAX_NAME) return null
  return { start, query }
}

/** The things a query offers: names that start with it, then those that contain it; each group by name. */
export function matches(things: readonly Thing[], query: string, limit = MAX_LIST): Thing[] {
  const wanted = nameKey(query)
  const byName = (a: Thing, b: Thing) => nameKey(a.name).localeCompare(nameKey(b.name), undefined, { numeric: true })
  const starts: Thing[] = []
  const contains: Thing[] = []
  for (const thing of things) {
    const key = nameKey(thing.name)
    if (key.startsWith(wanted)) starts.push(thing)
    else if (key.includes(wanted)) contains.push(thing)
  }
  return [...starts.sort(byName), ...contains.sort(byName)].slice(0, limit)
}

/** The text with a reference to `thing` written at `caret`, a space before it unless there is one (or the text starts there)
 * and a space after it, the caret behind that. What clicking a thing and Edit ▸ Reference in Chat write. */
export function insertChatReference(text: string, caret: number, thing: Thing): { text: string; caret: number } {
  const before = text.slice(0, caret)
  const after = text.slice(caret)
  const lead = before && !/\s$/.test(before) ? ' ' : ''
  const gap = after.startsWith(' ') ? '' : ' '
  const head = `${before}${lead}${encodeChatReference(thing.id, thing.name)}${gap}`
  return { text: `${head}${after}`, caret: head.length + (gap === '' ? 1 : 0) }
}

/** The message with every reference written with the name its thing has now (`nameOf`; the name it was written with where it
 * does not know the thing): what is sent, so that a name changed while the message was being written is not sent old. */
export function withCurrentNames(text: string, nameOf: (id: string) => string | undefined): string {
  return splitChatReferences(text)
    .map((s) => (s.type === 'text' ? s.text : encodeChatReference(s.id, nameOf(s.id) ?? s.name)))
    .join('')
}

/** The text with `thing` as a reference in place of the `#…` that was typed, the caret after it and a space (the one that
 * follows already, if there is one). */
export function withChatReference(text: string, hash: Hash, caret: number, thing: Thing): { text: string; caret: number } {
  const reference = encodeChatReference(thing.id, thing.name)
  const after = text.slice(caret)
  const gap = after.startsWith(' ') ? '' : ' '
  const head = `${text.slice(0, hash.start)}${reference}${gap}`
  return { text: `${head}${after}`, caret: head.length + (gap === '' ? 1 : 0) }
}
