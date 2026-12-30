/**
 * A composes text, as the server describes it, laid out on pages: the paragraphs in their styles, the floating
 * objects where they hang, page numbers. Pure: the caller fetches the fonts the text needs (see
 * {@link fontsNeeded}) and registers them in the {@link FontSet} first.
 *
 * Its input is the wire form of the document (`paragraphs`, the `resolved` CSS of `styles`, `page`, `objects`,
 * `shapes`, `images`, `containers`), so any client of a composes server can print exactly the same pages.
 *
 * @module
 */
import { DEFAULT_STYLE } from '../styles.generated'
import { layoutParagraph, type ParagraphLayout, type ParagraphOptions } from '../text/paragraph'
import { DOT_EM, DOT_STEP_EM, LEADER_GAP_EM } from '../text/leader'
import { itemGeometry, type ListItemRef, type ListRef, MARKER_GAP_EM, markerCss, type SchemeGeometry } from '../text/list-geometry'
import type { Hyphenator } from '../text/hyphenate'
import type { ParagraphStyle } from '../text/style'
import { insets, lineItems } from '../display/text'
import { NO_DECORATION } from '../text/css'
import { type DisplayList, type DisplayPage, type PathOp, type Rect, rectPath, walk } from '../display/list'
import { drawMissingSigns } from '../display/signs'
import { turnedBounds } from '../display/turning'
import { type Exclusion, MIN_SLOT_EM, type Wrap } from '../flow/exclusions'
import { type FlowBlock, type FlowItem, type FlowPage, type FlowTable, flowItems, locate, paginate } from '../flow/paginate'
import { Rows } from '../flow/rows'
import { layoutTable, type TableData, tableStyleIds } from '../flow/table'
import { contentBox, type PageGeometry, pageGeometry } from '../flow/paper'
import type { FontSet } from '../fonts/fontset'
import type { FontResolver } from '../fonts/resolve'
import { LAYOUT_VERSION } from '../version'
import {
  assetsOf,
  type ContainerInfo,
  cssOf,
  drawObject,
  type ImageInfo,
  type Note,
  objectFonts,
  type PageSetupData,
  pageNumberItems,
  px,
  type ShapeOutline,
  styleFont,
  Styles,
  type TextStyle,
  type VisualObject,
} from './objects'

export type { ImageInfo, Note, PageSetupData, ShapeOutline, TextStyle } from './objects'

/** A paragraph: `{id, style, text}` (runs are authorship only and do not change how it looks), and, for a list item,
 *  its place in its list and the marker the server counted for it (E9.21). A paragraph with a label and no item is a
 *  numbered heading (E9.22): its number hangs before it, in its own look. */
export interface TextParagraph {
  id: string
  style: string
  text: string
  item?: ListItemRef | null
  label?: { marker: string } | null
  /** Set when the paragraph is a table of contents (E9.31): its entries, each a line in its own style that leads to
   *  the paragraph `target`, and whether the target's page is drawn after it, a leader away. The pages are found here:
   *  the server never paginates (step F). */
  contents?: TextContents | null
  /** The page references in the words (step I): the page the paragraph `target` starts on goes in at `at` of `text`
   *  (offsets of `text` as given, in order). Found here, in at most three passes. */
  pageRefs?: readonly { at: number; target: string }[] | null
  /** The language stated for the paragraph (E17.7, D1858): it is hyphenated and shaped by it; `zxx`, no language, is
   *  not hyphenated at all. None: the text's. */
  language?: string | null
  /** The words that state a language of their own (offsets of `text` as given): those in another language than the
   *  paragraph's are not broken by its patterns (D1858). Hyphenating each by its own patterns is a later story. */
  wordLanguages?: readonly { start: number; end: number; language: string }[] | null
}
/** A table of contents as the layout draws it. */
export interface TextContents {
  entries: readonly { target: string; words: string; style: string }[]
  places: boolean
  leader: 'dots' | 'none'
}
/** A heading as the PDF's outline lists it: its words, its level (0 the title) and where it starts. */
export interface OutlineEntry {
  title: string
  level: number
  page: number
  top: number
}
/** A floating object as the server sends it (the shape all three apps share), anchored to a character. */
export interface TextObject extends VisualObject {
  /** `dx`/`dy` move the object off its anchor character, in the same units as `w`/`h` (D1023). `wrap` says how the text
   *  flows round it (D1061; none saved: over the text) and `gap` how far from it, in the same units. */
  anchor: { kind: 'paragraph'; holder: string; offset: number; dx?: number; dy?: number; wrap?: Wrap; gap?: number }
}

export interface TextDocument {
  paragraphs: readonly TextParagraph[]
  /** the tables of the text as `tables` gives them (with `totals`); an object of kind `table` with `ref` the id of one
   *  is where it hangs (E9.32) */
  tables?: readonly TableData[]
  styles: readonly TextStyle[]
  page: PageSetupData
  objects?: readonly TextObject[]
  shapes?: readonly ShapeOutline[]
  images?: readonly ImageInfo[]
  /** the containers the objects point at, with the picture last drawn of each (D390, D1701) */
  containers?: readonly ContainerInfo[]
  /** BCP 47 language of the text (D915), for shaping and hyphenation */
  language?: string | null
  /** the lists and their schemes, for where the items sit (E9.21); a text without lists needs neither */
  lists?: readonly ListRef[]
  schemes?: readonly SchemeGeometry[]
}

/** What laying out a text needs besides its fonts: the hyphenation patterns of its language, if the caller has them,
 *  and those of the languages its paragraphs state, by the tag as stated (a tag missing there has none). */
export interface TextLayoutOptions {
  hyphenator?: Hyphenator | null
  hyphenators?: ReadonlyMap<string, Hyphenator | null>
}

/** Stated for words that are never checked nor hyphenated (D1843). */
const NO_LANGUAGE = 'zxx'

/** Whether two tags are the same language for hyphenating (`de-CH` words in a `de` paragraph are broken as it is). */
function sameLanguage(a: string, b: string): boolean {
  return a.toLowerCase().split('-')[0] === b.toLowerCase().split('-')[0]
}

export interface TextPages {
  list: DisplayList
  /** the page (from 1) each paragraph starts on, by id: what a table of contents prints, and Page view shows */
  pageOf: Map<string, number>
  /** the headings, for the PDF's bookmarks (E9.31) */
  outline: OutlineEntry[]
  geometry: PageGeometry
  notes: Note[]
  /** image ids the display list draws */
  images: string[]
  /** the bytes of pictures that SVG pictures carry inside them, by the image id the display list uses */
  embedded: Map<string, Uint8Array>
}

/** A heading keeps its last line on the page of the next paragraph's first: the title and every heading, by the level
 *  the server says its style gives (E9.22). No list of style names: any style can be a heading. */
function keepsWithNext(style: string, styles: ReadonlyMap<string, TextStyle>): boolean {
  const level = styles.get(style)?.heading
  return level !== null && level !== undefined
}

/** A list item's marker as its own one-line paragraph, right-aligned in its box (from `left`, `step` wide less the gap
 *  to the text), upright and in the regular weight of the item's font; `x` is where the box starts in the paragraph. */
function markerOf(sheet: Styles, style: string, marker: string, indent: number, left: number, step: number, em: number): FlowBlock['marker'] {
  const own = sheet.marker(style)
  const plain: ParagraphStyle = { ...own, align: 'right', indentLeft: 0, indentRight: 0, firstLine: 0, spaceBefore: 0, spaceAfter: 0, whiteSpace: 'nowrap', underline: false, strike: false, hyphens: 'manual' }
  const width = Math.max(1, Math.round((step - MARKER_GAP_EM) * em))
  return { layout: layoutParagraph(sheet.fonts, plain, marker, width), x: indent + Math.round(left * em) }
}

/** How wide the box a heading's number is right-aligned in is, in em: room for "10.10.10" in a heading's size. */
const HEADING_NUMBER_EM = 5

/** The number of a numbered heading (E9.22): in the heading's own look, right-aligned in a box that ends a marker gap
 *  before the heading's text, so it hangs into the margin as the editor draws it. */
function headingNumberOf(sheet: Styles, own: ParagraphStyle, marker: string, em: number): FlowBlock['marker'] {
  const plain: ParagraphStyle = { ...own, align: 'right', indentLeft: 0, indentRight: 0, firstLine: 0, spaceBefore: 0, spaceAfter: 0, whiteSpace: 'nowrap', hyphens: 'manual' }
  const width = Math.round(HEADING_NUMBER_EM * em)
  return { layout: layoutParagraph(sheet.fonts, plain, marker, width), x: own.indentLeft - Math.round(MARKER_GAP_EM * em) - width }
}

/** How much room a page number takes at the end of an entry's lines: "000" in the entry's look and two leader gaps. */
function placeRoom(sheet: Styles, style: ParagraphStyle): number {
  const plain: ParagraphStyle = { ...style, align: 'left', indentLeft: 0, indentRight: 0, firstLine: 0, whiteSpace: 'nowrap', hyphens: 'manual' }
  const widest = layoutParagraph(sheet.fonts, plain, '000', 1_000_000).lines[0]?.natural ?? 0
  return widest + 2 * Math.round(LEADER_GAP_EM * style.size)
}

/** For each flow block, the paragraph of the text it is (or the entry of a table of contents it draws). */
interface Origin {
  paragraph: number
  /** set for a table: `paragraph` is the paragraph it follows */
  table?: true
  entry?: TextContents['entries'][number]
  contents?: TextContents
  room?: number
}

/** The page (from 1) each paragraph of the text starts on, by id. */
function pagesOf(starts: ReadonlyMap<number, { page: number }>, origins: readonly Origin[], paragraphs: readonly TextParagraph[]): Map<string, number> {
  const out = new Map<string, number>()
  for (const [i, at] of starts) if (!origins[i]!.entry && !origins[i]!.table) out.set(paragraphs[origins[i]!.paragraph]!.id, at.page + 1)
  return out
}

/** A paragraph's words with its page references filled in from `known` ("000", as wide as most pages, before then). */
function withPages(paragraph: TextParagraph, known: ReadonlyMap<string, number> | null): string {
  const refs = paragraph.pageRefs
  if (!refs?.length) return paragraph.text
  let out = ''
  let from = 0
  for (const ref of refs) {
    out += paragraph.text.slice(from, ref.at) + String(known?.get(ref.target) ?? '000')
    from = ref.at
  }
  return out + paragraph.text.slice(from)
}

/** The stretches of {@link withPages}'s words the patterns leave alone: the words stated in another language than the
 *  paragraph's (D1858), moved past the page numbers filled in before them. */
function noHyphenationOf(paragraph: TextParagraph, language: string | null, known: ReadonlyMap<string, number> | null): [number, number][] {
  const other = (paragraph.wordLanguages ?? []).filter((w) => w.start < w.end && !(language && sameLanguage(w.language, language)))
  if (!other.length) return []
  const refs = paragraph.pageRefs ?? []
  const added = (offset: number, inclusive: boolean) =>
    refs.reduce((n, r) => (r.at < offset || (inclusive && r.at === offset) ? n + String(known?.get(r.target) ?? '000').length : n), 0)
  return other.map((w) => [w.start + added(w.start, true), w.end + added(w.end, false)])
}

/** Where each flow block starts: the page (from 0), and the top of its first line on it, in page coordinates. */
function startsOf(flow: readonly FlowPage[], blocks: readonly FlowItem[]): Map<number, { page: number; top: number }> {
  const out = new Map<number, { page: number; top: number }>()
  for (const p of flow) {
    for (const l of p.lines) if (l.line === 0 && !out.has(l.block)) out.set(l.block, { page: p.index, top: l.top })
    for (const t of p.tables) if (!out.has(t.block)) out.set(t.block, { page: p.index, top: t.top })
  }
  for (let i = 0; i < blocks.length; i++) if (!out.has(i)) out.set(i, { page: 0, top: 0 }) // an empty paragraph has a line too
  return out
}

/** The page numbers of the tables of contents, right-aligned on each entry's last line with the leader before them, and
 *  each entry a link to its heading (E9.31, step F). The column was kept free when the entries were laid out. */
function contentsItems(
  fonts: FontSet,
  sheet: Styles,
  flow: readonly FlowPage[],
  blocks: readonly FlowItem[],
  origins: readonly Origin[],
  pageOf: ReadonlyMap<string, number>,
  starts: ReadonlyMap<number, { page: number; top: number }>,
  pages: DisplayPage[],
  box: { x: number; w: number },
): void {
  const targets = new Map<string, number>()
  origins.forEach((o, i) => {
    if (!o.entry && !o.table) targets.set(blocks[i]!.id, i)
  })
  for (const p of flow) {
    for (const l of p.lines) {
      const origin = origins[l.block]!
      const { entry, contents } = origin
      if (!entry?.target || !contents) continue
      const b = blocks[l.block] as FlowBlock
      const line = b.layout.lines[l.line]!
      const target = targets.get(entry.target)
      const to = target === undefined ? undefined : starts.get(target)
      if (to) pages[p.index]!.links = [...(pages[p.index]!.links ?? []), { rect: { x: l.x + line.x, y: l.top, w: Math.max(1, line.natural), h: line.height }, page: to.page, top: to.top }]
      if (l.line !== b.layout.lines.length - 1 || !contents.places || !origin.room) continue
      const page = pageOf.get(entry.target)
      if (page === undefined) continue
      const style = b.layout.style
      const plain: ParagraphStyle = { ...style, align: 'left', indentLeft: 0, indentRight: 0, firstLine: 0, whiteSpace: 'nowrap', hyphens: 'manual' }
      const number = layoutParagraph(sheet.fonts, plain, String(page), box.w)
      const first = number.lines[0]
      if (!first) continue
      const right = box.x + box.w - (style.indentRight - origin.room)
      const left = right - first.natural
      pages[p.index]!.items.push(...lineItems(fonts, number, first, left, l.top + line.baseline - first.baseline))
      if (contents.leader !== 'dots') continue
      const em = style.size
      const from = l.x + line.x + line.natural + Math.round(LEADER_GAP_EM * em)
      const until = left - Math.round(LEADER_GAP_EM * em)
      const step = Math.max(1, Math.round(DOT_STEP_EM * em))
      const size = Math.max(1, Math.round(DOT_EM * em))
      const ops: PathOp[] = []
      for (let x = until - size; x >= from; x -= step) ops.push(...rectPath({ x, y: l.top + line.baseline - size, w: size, h: size }))
      if (ops.length) pages[p.index]!.items.push({ kind: 'path', ops, fill: style.color, stroke: null, lineWidth: 0 })
    }
  }
}

/** The distance the text keeps from an object that gives none, CSS pixels (the model's default). */
const DEFAULT_GAP = 8

/** Whether text gives way to an object: *around* and *above and below* take room, *over* and *behind* do not. */
const takesRoom = (o: TextObject): boolean => o.anchor.wrap === 'around' || o.anchor.wrap === 'above-below'

/** An object as it stands on a page: the page (from 0) and its frame in page coordinates. */
interface Standing {
  page: number
  /** the frame it is drawn from (and turned about its centre) */
  frame: Rect
  /** the box that holds it turned (D1700): what the words give way to (D1704) */
  box: Rect
}

/** Where a paragraph's first line would stand: a page (from 0) and a top in that page's content box. */
type Start = { page: number; top: number }

/** How often text beside objects is laid out again, after each object is placed, before it is taken as it is: the
 *  first pass places the paragraphs by the rows of the text as it stood, and every later one by where they then stand. */
const MAX_WRAP_PASSES = 6

/** composes' default style: what a paragraph with a style the text does not have is drawn in. */
const BODY = DEFAULT_STYLE.composes

/** The tables an object of the text shows, by the id of the object (E9.32). */
function shownTables(doc: TextDocument): Map<string, TableData> {
  const byId = new Map((doc.tables ?? []).map((t) => [t.id, t]))
  const out = new Map<string, TableData>()
  for (const o of doc.objects ?? []) {
    const table = o.kind === 'table' && o.ref ? byId.get(o.ref) : undefined
    if (table) out.set(o.id, table)
  }
  return out
}

/**
 * The SHA-256 of every font file laying out `doc` needs, as `resolver` picks them, so the caller can fetch them
 * before calling {@link layoutText}.
 */
export function fontsNeeded(doc: TextDocument, resolver: FontResolver): string[] {
  const styles = new Map(doc.styles.map((s) => [s.id, s]))
  const out = new Set<string>()
  for (const id of new Set(doc.paragraphs.flatMap((b) => [b.style, ...(b.contents?.entries.map((e) => e.style) ?? [])]))) {
    const face = styleFont(cssOf(styles, id, BODY), resolver)
    if (face) out.add(face)
  }
  for (const id of new Set(doc.paragraphs.filter((b) => b.item && b.label?.marker).map((b) => b.style))) {
    const face = styleFont(markerCss(cssOf(styles, id, BODY)), resolver)
    if (face) out.add(face)
  }
  for (const face of objectFonts(doc.objects ?? [], styles, assetsOf(doc), resolver, BODY)) out.add(face)
  for (const table of shownTables(doc).values()) {
    for (const id of tableStyleIds(table)) {
      const face = styleFont(cssOf(styles, id, BODY), resolver)
      if (face) out.add(face)
    }
  }
  return [...out].sort()
}

/**
 * Lay out `doc` on its pages. Every font {@link fontsNeeded} names must be in `fonts`. `options.hyphenator` holds
 * the patterns of the text's language, for the styles with `hyphens: auto` (D912).
 */
export function layoutText(doc: TextDocument, fonts: FontSet, resolver: FontResolver, options: TextLayoutOptions = {}): TextPages {
  const p = doc.page
  const geometry = pageGeometry(p.width, p.height, p.orientation, { top: p.margins[0], right: p.margins[1], bottom: p.margins[2], left: p.margins[3] })
  const box = contentBox(geometry)
  const notes: Note[] = []
  const sheet = new Styles(doc.styles, fonts, resolver, doc.language, BODY, notes)
  const styles = sheet.byId
  // ---- the flow
  const hyphenator = options.hyphenator ?? null
  const paragraphOptions = { hyphenator }
  /** the patterns a paragraph that states `language` is broken by (D1858): none for no language */
  const hyphenatorOf = (language: string | null | undefined): Hyphenator | null => {
    if (!language) return hyphenator
    if (language === NO_LANGUAGE) return null
    if (options.hyphenators?.has(language)) return options.hyphenators.get(language) ?? null
    return doc.language && language.toLowerCase() === doc.language.toLowerCase() ? hyphenator : null
  }
  /** what the notes say of hyphenation: the languages without patterns, and whether a text with none wants it */
  const unhyphenated = new Set<string>()
  let unstated = false
  const used = new Set<string>(hyphenator ? [hyphenator.id] : [])
  const lists = doc.lists ?? []
  const schemes = doc.schemes ?? []
  /** The objects text gives way to, each where the text with the ones before it in place put it (D1061, D1703). */
  const wrapping: { o: TextObject; at: Standing }[] = []
  const gapOf = (o: TextObject): number => px(o.anchor.gap ?? DEFAULT_GAP)
  /** The bands the objects of a page keep free, in the coordinates of a paragraph whose content box starts at
   *  (`left`, `top`) of the page. */
  const exclusionsOn = (page: number, left: number, top: number): Exclusion[] =>
    wrapping.filter(({ at }) => at.page === page).map(({ o, at }) => ({ box: { ...at.box, x: at.box.x - left, y: at.box.y - top }, wrap: o.anchor.wrap as Wrap, gap: gapOf(o) }))
  /** The flow blocks of the text, with page references as `known` has them ("000" before they are known), and for
   *  each flow block the paragraph of the text it is (or the entry of a table of contents it draws). */
  const shown = shownTables(doc)
  const tableObjects = (doc.objects ?? []).filter((o) => o.kind === 'table')
  for (const o of tableObjects) {
    const table = shown.get(o.id)
    if (!table) notes.push({ kind: 'object', object: o.id, reason: 'its table is missing' })
    else if (table.placement === 'float') notes.push({ kind: 'object', object: o.id, reason: 'a floating table is printed in the flow, below its paragraph' })
  }
  /** The tables that hang from a paragraph, in the order of their anchors, as flow items. */
  const spaceAfter = sheet.paragraph(BODY).style.spaceAfter
  const laidTables = new Map<string, FlowTable>()
  const tablesAfter = (paragraph: string): FlowTable[] =>
    tableObjects
      .filter((o) => o.anchor.holder === paragraph && shown.has(o.id))
      .sort((a, b) => a.anchor.offset - b.anchor.offset)
      .map((o) => {
        let laid = laidTables.get(o.id)
        if (!laid) {
          laid = { id: o.id, table: layoutTable(fonts, sheet, shown.get(o.id)!, box.w, paragraphOptions), spaceBefore: 0, spaceAfter }
          laidTables.set(o.id, laid)
        }
        return laid
      })
  /** The layouts of the paragraphs no object reaches, by id and words. */
  const unwrapped = new Map<string, ParagraphLayout>()
  /** The layouts of the paragraphs objects reach, by id and words: where each started, and how many objects stood on
   *  each page whose room it read. */
  const wrapped = new Map<string, { start: Start; read: readonly [number, number][]; layout: ParagraphLayout; rows: Rows }>()
  /** How many objects the text gives way to stand on a page. */
  const placedOn = (page: number): number => wrapping.reduce((n, { at }) => n + (at.page === page ? 1 : 0), 0)
  const build = (known: ReadonlyMap<string, number> | null, around: ReadonlyMap<number, Start> | null = null) => {
    const origins: Origin[] = []
    const rows = new Map<number, Rows>()
    const withTables = (b: TextParagraph, index: number, own: FlowBlock[]): FlowItem[] => {
      const after = tablesAfter(b.id)
      for (let k = 0; k < after.length; k++) origins.push({ paragraph: index, table: true })
      return [...own, ...after]
    }
    /** the flow blocks of a paragraph (the entries of a table of contents are one each) */
    const paragraphsOf = (b: TextParagraph, index: number): FlowBlock[] => {
      if (b.contents) {
        const contents = b.contents
        const entries = contents.entries.length ? contents.entries : [{ target: '', words: '', style: b.style }]
        return entries.map((entry, k) => {
          const r = sheet.paragraph(entry.style)
          // the page column has a fixed width (room for "000"), so filling it in never moves a line (mock-up D)
          const room = contents.places && entry.target ? placeRoom(sheet, r.style) : 0
          const style: ParagraphStyle = { ...r.style, indentRight: r.style.indentRight + room, keepWithNext: k < entries.length - 1 }
          const inset = insets(r.decoration)
          origins.push({ paragraph: index, entry, contents, room })
          const id = k ? `${b.id}~${k}` : b.id
          return { id, layout: layoutParagraph(fonts, style, entry.words, box.w - inset.left - inset.right, paragraphOptions), decoration: r.decoration }
        })
      }
      origins.push({ paragraph: index })
      const flowIndex = origins.length - 1
      const r = sheet.paragraph(b.style)
      const item = itemGeometry(doc.paragraphs, index, lists, schemes)
      const em = r.style.size
      const start = around?.get(flowIndex)
      // a paragraph's stated language: what it is shaped and hyphenated by; no language is shaped by none (D1858)
      const own = b.language ?? null
      const shaped: ParagraphStyle = { ...r.style }
      if (own === NO_LANGUAGE) delete shaped.language
      else if (own) shaped.language = own
      const style: ParagraphStyle = {
        ...shaped,
        // beside an object a page break is where the rows say (D1062), so there is no room for widow and orphan control
        ...(start ? { orphans: 1, widows: 1 } : {}),
        keepWithNext: keepsWithNext(b.style, styles),
        // a list item's text starts after its marker's box; the gap to the next item of its list replaces its space after
        ...(item ? { indentLeft: r.style.indentLeft + Math.round(item.pad * em) } : {}),
        ...(item && item.gap !== null ? { spaceAfter: Math.round(item.gap * em) } : {}),
      }
      const language = own ?? doc.language ?? null
      const patterns = hyphenatorOf(own)
      if (style.hyphens === 'auto' && b.text) {
        if (patterns) used.add(patterns.id)
        else if (!language) unstated = true
        else if (language !== NO_LANGUAGE) unhyphenated.add(language)
      }
      const ownOptions: ParagraphOptions = { hyphenator: patterns, noHyphenation: noHyphenationOf(b, language, known) }
      const inset = insets(r.decoration)
      const width = box.w - inset.left - inset.right
      const marker = !b.label?.marker
        ? undefined
        : item
          ? markerOf(sheet, b.style, b.label.marker, r.style.indentLeft, item.left, item.step, em)
          : headingNumberOf(sheet, r.style, b.label.marker, em)
      const words = withPages(b, known)
      const key = `${b.id}\u0000${words}`
      if (!start) {
        // no object reaches it: laid out once and kept, however often the text round the objects is laid out again
        let laid = unwrapped.get(key)
        if (!laid) unwrapped.set(key, (laid = layoutParagraph(fonts, style, words, width, ownOptions)))
        return [{ id: b.id, layout: laid, decoration: r.decoration, ...(marker ? { marker } : {}) }]
      }
      // one that objects reach is laid out again only when it starts elsewhere, or an object was placed on a page it
      // read the room on: placing an object leaves the paragraphs on the other pages as they were
      const kept = wrapped.get(key)
      if (kept && kept.start.page === start.page && kept.start.top === start.top && kept.read.every(([page, n]) => placedOn(page) === n)) {
        rows.set(flowIndex, kept.rows)
        return [{ id: b.id, layout: kept.layout, decoration: r.decoration, ...(marker ? { marker } : {}) }]
      }
      const read: [number, number][] = []
      let made: Rows | null = null
      const options: ParagraphOptions = {
        ...ownOptions,
        slots: (widest) => {
          made = new Rows({
            start,
            lineHeight: style.lineHeight,
            pageHeight: box.h,
            column: { left: 0, right: width },
            exclusions: (page) => {
              read.push([page, placedOn(page)])
              return exclusionsOn(page, box.x + inset.left, box.y)
            },
            minWidth: Math.max(Math.round(MIN_SLOT_EM * em), Math.min(widest, Math.floor(width / 2))),
          })
          return made
        },
      }
      const layout = layoutParagraph(fonts, style, words, width, options)
      if (made) {
        rows.set(flowIndex, made)
        wrapped.set(key, { start, read, layout, rows: made })
      }
      return [{ id: b.id, layout, decoration: r.decoration, ...(marker ? { marker } : {}) }]
    }
    const blocks: FlowItem[] = doc.paragraphs.flatMap((b, index): FlowItem[] => withTables(b, index, paragraphsOf(b, index)))
    return { blocks, origins, rows }
  }
  // ---- at most three passes: a page reference can move a line, and the line a page break (mock-up D, D901)
  const referring = doc.paragraphs.some((b) => b.pageRefs?.length)
  const wanted = new Set(doc.paragraphs.flatMap((b) => (b.pageRefs ?? []).map((ref) => ref.target)))
  let known: Map<string, number> | null = null
  let built = build(null)
  let flow = paginate(built.blocks, geometry)
  let starts = startsOf(flow, built.blocks)
  let pageOf = pagesOf(starts, built.origins, doc.paragraphs)
  for (let pass = 2; referring && pass <= 3; pass++) {
    if (known && [...wanted].every((target) => known!.get(target) === pageOf.get(target))) break
    known = pageOf
    built = build(known)
    flow = paginate(built.blocks, geometry)
    starts = startsOf(flow, built.blocks)
    pageOf = pagesOf(starts, built.origins, doc.paragraphs)
    if (pass === 3 && [...wanted].some((target) => known!.get(target) !== pageOf.get(target))) {
      notes.push({ kind: 'pages', reason: 'the page references did not settle in three passes; some may be one page off' })
    }
  }
  // ---- text round the objects that take room (D1061, D1062)
  /** An object on the page its anchor character stands on in `at`, the box that holds it turned kept inside the margins
   *  across and above the bottom margin (D1704), or `null` when the character is nowhere. */
  const standing = (o: TextObject, at: { flow: readonly FlowPage[]; blocks: readonly FlowItem[] }): Standing | null => {
    const index = at.blocks.findIndex((b) => b.id === o.anchor.holder)
    const spot = index < 0 ? null : locate(at.flow, at.blocks, index, o.anchor.offset)
    if (!spot) return null
    // at the top left of the character's letters, as the editor measures it (D1703)
    const wanted = { x: spot.x + px(o.anchor.dx ?? 0), y: spot.letters + px(o.anchor.dy ?? 0), w: px(o.w), h: px(o.h) }
    const held = turnedBounds(wanted, o.rotation)
    // the left and the top margin win when the box is larger than the room
    const dx = Math.max(box.x, Math.min(held.x, box.x + box.w - held.w)) - held.x
    const dy = Math.max(box.y, Math.min(held.y, geometry.height - geometry.margin.bottom - held.h)) - held.y
    return { page: spot.page, frame: { ...wanted, x: wanted.x + dx, y: wanted.y + dy }, box: { ...held, x: held.x + dx, y: held.y + dy } }
  }
  const takers = (doc.objects ?? []).filter((o) => o.kind !== 'table' && takesRoom(o))
  if (takers.length) {
    /** The paragraph a line stands in: a placed line belongs to a paragraph, never to a table. */
    const paragraphAt = (index: number): FlowBlock => built.blocks[index] as FlowBlock
    /** The paragraphs the objects may reach, with where each starts (before a row was pushed down), by flow block. */
    const reached = (): Map<number, Start> => {
      const first = new Map<number, Start>()
      const last = new Map<number, number>()
      /** where each block ends: its page and the bottom of its last line or row, in the content box */
      const ends = new Map<number, Start>()
      for (const pg of flow) {
        for (const t of pg.tables) {
          const row = t.rows.at(-1)
          if (row) ends.set(t.block, { page: pg.index, top: row.y + row.h - box.y })
        }
        for (const l of pg.lines) {
          const line = paragraphAt(l.block).layout.lines[l.line]!
          if (l.line === 0 && !first.has(l.block)) first.set(l.block, line.newPage ? pushedStart(l.block, ends) : { page: pg.index, top: l.top - (line.lead ?? 0) - box.y })
          last.set(l.block, pg.index)
          ends.set(l.block, { page: pg.index, top: l.top + line.height - box.y })
        }
      }
      const out = new Map<number, Start>()
      for (const [i, at] of first) {
        if (built.origins[i]!.entry) continue
        const end = last.get(i)!
        if (wrapping.some(({ o, at: s }) => s.page >= at.page && s.page <= end + 1 && (s.page > at.page || s.box.y - box.y + s.box.h + gapOf(o) > at.top))) out.set(i, at)
      }
      return out
    }
    /** Where a paragraph the objects pushed onto a new page would start without them: below the block before it, as
     *  pagination puts a paragraph (the larger of the spaces between them, then its top inset). */
    const pushedStart = (block: number, ends: ReadonlyMap<number, Start>): Start => {
      const before = built.blocks[block - 1]
      const end = ends.get(block - 1)
      if (!before || !end) return { page: 0, top: 0 }
      const own = paragraphAt(block)
      const [after, below] = 'table' in before ? [before.spaceAfter, 0] : [before.layout.style.spaceAfter, insets(before.decoration ?? NO_DECORATION).bottom]
      return { page: end.page, top: end.top + below + Math.max(after, own.layout.style.spaceBefore) + insets(own.decoration ?? NO_DECORATION).top }
    }
    /** Every line of a wrapped paragraph stands where its row said it would. */
    const agree = (): boolean => {
      for (const pg of flow) {
        for (const l of pg.lines) {
          const r = built.rows.get(l.block)?.place(l.line)
          if (r && (r.page !== pg.index || r.y !== l.top - box.y)) return false
        }
      }
      return true
    }
    /** What `built` was laid out with: the paragraphs the objects reach, and the pages its page references read. */
    let around = new Map<number, Start>()
    let using: ReadonlyMap<string, number> | null = known
    /** The text laid out again round the objects placed so far until the paragraphs stay where they are, at most
     *  `MAX_WRAP_PASSES` times; whether they did. */
    const settle = (): boolean => {
      for (let pass = 0; ; pass++) {
        const next = reached()
        const same = next.size === around.size && [...next].every(([i, at]) => around.get(i)?.page === at.page && around.get(i)?.top === at.top)
        if (same && agree() && (!referring || [...wanted].every((t) => using?.get(t) === pageOf.get(t)))) return true
        if (pass === MAX_WRAP_PASSES) return false
        around = next
        using = referring ? pageOf : null
        built = build(using, around)
        flow = paginate(built.blocks, geometry)
        starts = startsOf(flow, built.blocks)
        pageOf = pagesOf(starts, built.origins, doc.paragraphs)
      }
    }
    // one after the other, in the order of their characters (D1703): each where the text with the ones before it in
    // place puts its character; its own wrap never moves it
    const order = new Map(doc.paragraphs.map((b, i) => [b.id, i]))
    const textOrder = (a: TextObject, b: TextObject) =>
      (order.get(a.anchor.holder) ?? Infinity) - (order.get(b.anchor.holder) ?? Infinity) || a.anchor.offset - b.anchor.offset || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
    let settled = true
    for (const o of [...takers].sort(textOrder)) {
      const at = standing(o, { flow, blocks: built.blocks })
      if (!at) continue
      wrapping.push({ o, at })
      settled = settle() && settled
    }
    if (!settled) notes.push({ kind: 'wrap', reason: 'the text round the objects did not settle in six passes; a line may be a page off' })
  }
  const { blocks, origins } = built
  if (unstated) notes.push({ kind: 'hyphenation', reason: 'the text has no language set' })
  for (const language of unhyphenated) notes.push({ kind: 'hyphenation', reason: 'there are no hyphenation patterns for {language}', values: { language } })
  const pages: DisplayPage[] = flowItems(fonts, flow, blocks, geometry)
  contentsItems(fonts, sheet, flow, blocks, origins, pageOf, starts, pages, box)

  // ---- floating objects, where they hang: the ones text gave way to where they were placed in text order (D1703), the
  // others where their character stands now (over or behind the text, which does not give way)
  const assets = assetsOf(doc)
  const usedImages: string[] = []
  const embedded = new Map<string, Uint8Array>()
  const placed = new Map(wrapping.map(({ o, at }) => [o.id, at]))
  for (const o of doc.objects ?? []) {
    if (o.kind === 'table') continue // in the flow, above
    const at = placed.get(o.id) ?? standing(o, { flow, blocks })
    if (!at) continue
    const group = drawObject(o, at.frame, { ...assets, fonts, resolver, styles: sheet, notes, embedded, paragraphOptions, chartNote: 'charts cannot be printed from a text yet' })
    if (!group) continue
    for (const it of walk(group.items)) if (it.kind === 'image' && !usedImages.includes(it.image)) usedImages.push(it.image)
    // behind the text it is drawn first, so the words lie over it
    if (o.anchor.wrap === 'behind') pages[at.page]!.items.unshift(group)
    else pages[at.page]!.items.push(group)
  }

  // ---- page numbers, centred in the bottom margin (the same in every app)
  if (p.page_numbers) pageNumberItems(fonts, pages, geometry, sheet.paragraph(BODY).style)

  notes.push(...drawMissingSigns(fonts, pages))

  const outline: OutlineEntry[] = []
  for (const [i, at] of starts) {
    if (origins[i]!.table) continue
    const b = doc.paragraphs[origins[i]!.paragraph]!
    const level = origins[i]!.entry ? null : styles.get(b.style)?.heading
    if (level !== null && level !== undefined && b.text.trim()) outline.push({ title: b.text.trim(), level, page: at.page, top: at.top })
  }

  return {
    list: { layoutVersion: LAYOUT_VERSION, shaper: fonts.shaperId, ...(used.size ? { hyphenation: [...used].join(' ') } : {}), pages },
    pageOf,
    outline,
    geometry,
    notes,
    images: usedImages,
    embedded,
  }
}

