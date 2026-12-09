// A text session as the composes adapter of the layout library (`layoutText`) reads it: what the session holds
// (paragraphs, styles, page, and the objects with the pictures, outlines and containers they point at, D1701) and the
// tables the preview fetched with their totals. `source.ts` lays it out.
import { utf8Decode, type ContainerInfo, type ImageInfo, type TextDocument } from '@claudia/layout'
import type { Paragraph } from '../paragraphs'
import type { ContainerDef } from '../containers'
import { entryWords } from '../contents'
import { translate as t } from '../i18n'
import { FIELD_CHAR, partsOf, readAs, type RefField } from '../references'
import type { StyleView } from '../style-css'
import type { TableInfo } from '../tables'
import type { TextState } from '../text-session'
import { DEFAULT_PAGE } from './setup'

/** What printing a text reads of its session's state. */
export type PrintedText = Pick<TextState, 'paragraphs' | 'styles' | 'page' | 'language' | 'lists' | 'schemes' | 'objects' | 'shapes' | 'images' | 'containers'>

/** The base64 of a server answer as bytes. */
export function fromBase64(data: string): Uint8Array {
  const bin = atob(data)
  const out = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i)
  return out
}

/** A paragraph as the layout library reads it, with the language it states and its words that state one of their own
 *  (E17.7, D1858); a table of contents (E9.31) with its entries, whose pages the layout finds (step F). */
function printedParagraph(b: Paragraph): TextDocument['paragraphs'][number] {
  if (!b.generated) {
    const { text, pageRefs, at } = printedWords(b)
    const wordLanguages = statedWords(b.runs, at)
    return {
      id: b.id,
      style: b.style,
      text,
      ...(pageRefs ? { pageRefs } : {}),
      item: b.item ?? null,
      label: b.label ? { marker: b.label.marker } : null,
      ...(b.language ? { language: b.language } : {}),
      ...(wordLanguages.length ? { wordLanguages } : {}),
    }
  }
  const entries = (b.entries ?? []).map((e) => ({ target: e.target, words: entryWords(e), style: e.style }))
  return { id: b.id, style: b.style, text: '', contents: { entries, places: b.generated.places, leader: b.generated.leader } }
}

/** The stretches of a paragraph whose runs state a language (offsets of its words as they print, `at`). */
function statedWords(runs: Paragraph['runs'], at: (offset: number) => number): { start: number; end: number; language: string }[] {
  const out: { start: number; end: number; language: string }[] = []
  let offset = 0
  for (const [length, , , language] of runs) {
    const start = offset
    offset += length
    if (!language || !length) continue
    const last = out.at(-1)
    if (last && last.language === language && last.end === at(start)) last.end = at(offset)
    else out.push({ start: at(start), end: at(offset), language })
  }
  return out
}

/** A paragraph's words as they print: each reference as what it reads as (step H), and a page reference left for the
 *  layout to fill in (`pageRefs`, step I); `at` gives where an offset of the paragraph's text is in them. */
function printedWords(b: Paragraph): { text: string; pageRefs?: { at: number; target: string }[]; at: (offset: number) => number } {
  if (!b.fields?.length) return { text: b.text, at: (offset) => offset }
  let text = ''
  const pageRefs: { at: number; target: string }[] = []
  /** where each part of the paragraph's text starts, there and in print */
  const starts: [number, number][] = []
  const parts = partsOf(b.text)
  for (const part of parts) {
    starts.push([part.start, text.length])
    if (part.kind === 'words') text += part.text
    else if (b.shown?.[part.index]?.state === 'page' && b.fields[part.index]?.kind === 'ref') pageRefs.push({ at: text.length, target: (b.fields[part.index] as RefField).target })
    else text += readAs(FIELD_CHAR, b.shown?.slice(part.index, part.index + 1))
  }
  const at = (offset: number): number => {
    for (let i = starts.length - 1; i >= 0; i--) {
      const [from, to] = starts[i]!
      if (offset < from) continue
      // inside words: as far in; at or after a reference: past what it reads as
      return parts[i]!.kind === 'words' ? to + (offset - from) : offset === from ? to : (starts[i + 1]?.[1] ?? text.length)
    }
    return offset
  }
  return pageRefs.length ? { text, pageRefs, at } : { text, at }
}

/** The pictures a document holds as the layout library reads them: an SVG picture is drawn from its text (D914), the
 *  others from their bytes. */
export function printedImages(images: Iterable<{ id: string; format: string; data: string; width?: number; height?: number }>): ImageInfo[] {
  return [...images].map((i) => ({
    id: i.id,
    format: i.format,
    ...(i.width && i.height ? { width: i.width, height: i.height } : {}), // a picture box's picture is cut from it (E10.27)
    ...(i.format === 'svg' ? { svg: utf8Decode(fromBase64(i.data)) } : {}),
  }))
}

/** The containers a document holds, with the picture last drawn of each (D390), as the layout library reads them. */
export function printedContainers(containers: Record<string, ContainerDef>): ContainerInfo[] {
  return Object.values(containers).map((c) => ({ id: c.id, image: c.image }))
}

/** The text as the layout library reads it: a list item with the marker the server counted for it, so the printed
 *  pages draw the same markers as the editor; the objects as the server sent them (D1701). */
export function textDocument(state: PrintedText, tables: readonly TableInfo[] = []): TextDocument {
  return {
    paragraphs: state.paragraphs.map(printedParagraph),
    lists: state.lists.map((l) => ({ id: l.id, scheme: l.scheme })),
    schemes: state.schemes.map((s) => ({ id: s.id, indent: s.indent, gap: s.gap })),
    styles: Object.values(state.styles).map((s: StyleView) => ({ id: s.id, based_on: s.based_on, resolved: s.resolved, heading: s.heading ?? null })),
    page: state.page ?? DEFAULT_PAGE,
    objects: Object.values(state.objects),
    // the total row starts with the word the view shows there
    tables: tables.map((table) => ({ ...table, total_label: t('Total') })),
    shapes: Object.values(state.shapes),
    images: printedImages(Object.values(state.images)),
    containers: printedContainers(state.containers),
    language: state.language ?? null,
  }
}
