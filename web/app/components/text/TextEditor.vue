<script setup lang="ts">
// The text, drawn from the session's replica. The browser never changes it: every input is caught (`beforeinput`), turned
// into a request, and the text appears when the server's events arrive. What is typed but not yet sent is drawn at the
// caret as an overlay. Selections are translated between the page and the model (paragraph, offset).
import { computed, nextTick, onBeforeUnmount, onBeforeUpdate, onMounted, onUpdated, ref, shallowRef, watch } from 'vue'
import { leaderCss } from '@claudia/layout'
import { viewTints } from '~/lib/replay-tint'
import { colorOf } from '~/lib/people'
import type { Paragraph, Pos } from '~/lib/paragraphs'
import { headingNumberLayout, itemLayout } from '~/lib/list-layout'
import { headingAttrs, paragraphCss, semanticTag } from '~/lib/style-css'
import type { ComposesWindowSession } from '~/lib/window-session'
import type { MarkedPreview, MarkedWords } from '~/lib/window-state'
import { clickedInPreview } from '~/lib/protocol-4/editor-marks'
import { FIELD_CHAR, fieldIndex, fieldTarget, partsOf, type Shown } from '~/lib/references'
import type { TextMark } from '~/lib/text-search-host'
import { isParagraphGloss, type GlossView } from '~/lib/glasses'
import { useI18n } from '~/lib/i18n'
import { usePointed } from '~/lib/pointed'
import { columnOf, letsGoOfObject } from '~/lib/text-object-layer'
import { nearestParagraph } from '~/lib/text-object-host'
import { wrapOf } from '~/lib/wrap'
import { floatStyle, measureFloats, takesRoom, type Hung, type WrapFloat, type WrapPage } from '~/lib/wrap-flow'
import { pointer } from '~/lib/objects'
import TableView from '~/components/text/TableView.vue'
import TextObjectLayer from '~/components/text/TextObjectLayer.vue'
import { backPastContents, beforeLast, endOfText, pastContents, pastTable, tableAbove, tableBelow, type Landing, type PathParagraph } from '~/lib/text-path'

const { t } = useI18n()

const props = defineProps<{
  session: ComposesWindowSession
  view: 'flow' | 'page'
  authors: boolean
  active: string | null
  marks?: TextMark[]
  /** The glosses her glasses left (E17.6): drawn in each pair's own kind of mark, hers alone (D1840, D1851). */
  glosses?: GlossView[]
  pages?: ReadonlyMap<string, number> | null
}>()
const emit = defineEmits<{
  proposal: [id: string]
  /** `gloss`: the glossed word the pointer pressed, whose alternatives come first (D1851); a browser does not always
   * move the caret on a right press. From the keyboard, the gloss at the caret is meant. */
  'style-menu': [at: { x: number; y: number; gloss?: string }]
  contents: [paragraph: string]
  'reference-menu': [at: { paragraph: string; index: number; x: number; y: number }]
  'table-options': [table: string]
  /** The right button on a floating object or on a table: its menu opens there (D1225, D1224). */
  'object-menu': [at: { id: string; x: number; y: number }]
  /** The pointer rests on a glossed word: its gloss opens there (D1851). */
  gloss: [at: { id: string; x: number; y: number }]
}>()

const state = props.session.state
/** What a replay marks (D553): a paragraph as a whole, whichever stretch of it changed. */
const tints = computed(() => viewTints(state))
const replayClass = (id: string) => {
  const tint = tints.value.paragraph(id)
  return tint && `replay-${tint}`
}
const root = ref<HTMLElement | null>(null)
const scroller = ref<HTMLElement | null>(null)
const renderKey = ref(0)
let composing = false
// A paragraph is drawn from the CSS of its style (D73); the element only says what it is (a heading, a quote).
const tagOf = (style: string) => semanticTag(Object.values(state.styles), style)
const headingOf = (style: string) => headingAttrs(Object.values(state.styles), style)
// `resolved`, not `computed`: a palette role is a colour by the time it reaches the page (D200).
const cssOf = (style: string) => paragraphCss(state.styles[style]?.resolved ?? {})

/** A list item's indent and gap, from the scheme of its list (E9.21), or a numbered heading's marker gap (E9.22); the
 * marker itself is drawn by CSS. */
const layoutOf = (at: number) => itemLayout(state.paragraphs, at, state.lists, state.schemes, cssOf(state.paragraphs[at]?.style ?? '')) ?? (state.paragraphs[at]?.label ? headingNumberLayout() : {})

// ------------------------------------------------------------------------------ what is drawn
interface TextSeg {
  kind: 'text'
  key: string
  start: number
  text: string
  author: string | null
  via: string | null
  proposal: string | null
  remark: boolean
  zone: string | null
  zoneOwner: string | null
  /** What a search found here (E9.28): drawn with a band and an underline, and the one being looked at with an outline. */
  found: 'match' | 'current' | null
  /** The gloss on these words, and the glasses that left it (E17.6): each pair has its own kind of mark (D1851). */
  gloss: string | null
  glasses: string | null
  /** What others do with these words (D3134), the strongest first: held, waiting, selected. */
  others: MarkedWords[]
  /** The words of a preview are drawn in place of these, which stay in the page for its places to be counted. */
  replaced: boolean
}
/** What someone types in the words they hold: drawn in the text and no part of it. */
interface PreviewSeg {
  kind: 'preview'
  key: string
  preview: MarkedPreview
}
interface OtherSeg {
  kind: 'overlay' | 'caret' | 'reply'
  key: string
  text: string
  color?: string
  at?: number
  id?: string
}
/** A reference (step H): one character of the text, drawn as an atom that reads as what the server derived. */
interface FieldSeg {
  kind: 'field'
  key: string
  start: number
  index: number
  text: string
  state: Shown['state']
  target: string
}
type Seg = TextSeg | OtherSeg | FieldSeg | PreviewSeg

const STRONGEST: MarkedWords['kind'][] = ['held', 'pending', 'selected']
const previewsIn = (paragraph: string) => (state.others?.previews ?? []).filter((p) => p.paragraph === paragraph)

const clamp = (n: number, max: number) => Math.max(0, Math.min(n, max))

function segmentsOf(paragraph: Paragraph): Seg[] {
  const len = paragraph.text.length
  const cuts = new Set([0, len])
  if (props.authors) {
    let at = 0
    for (const run of paragraph.runs) cuts.add((at += run[0]))
  }
  const marks = state.proposals.filter((s) => s.paragraph === paragraph.id)
  for (const s of marks) {
    cuts.add(clamp(s.start, len))
    cuts.add(clamp(s.end, len))
  }
  const hits = (props.marks ?? []).filter((m) => m.paragraph === paragraph.id)
  for (const h of hits) {
    cuts.add(clamp(h.start, len))
    cuts.add(clamp(h.end, len))
  }
  const glossed = (props.glosses ?? []).filter((g) => g.paragraph === paragraph.id && !isParagraphGloss(g)) // a paragraph's has its tick
  for (const g of glossed) {
    cuts.add(clamp(g.start, len))
    cuts.add(clamp(g.end, len))
  }
  const zones: { user: string; start: number; end: number }[] = []
  const carets: { user: string; at: number }[] = []
  for (const [user, hold] of Object.entries(state.presence)) {
    for (const r of hold.regions) {
      if (r.kind !== 'text' || r.paragraph !== paragraph.id) continue
      const [start, end] = [clamp(r.start, len), clamp(r.end, len)]
      if (start < end) {
        zones.push({ user, start, end })
        cuts.add(start)
        cuts.add(end)
      } else {
        carets.push({ user, at: start })
        cuts.add(start)
      }
    }
  }
  const marked = (state.others?.words ?? []).filter((m) => m.paragraph === paragraph.id)
  const previews = previewsIn(paragraph.id)
  for (const m of [...marked, ...previews]) cuts.add(clamp(m.start, len)).add(clamp(m.end, len))
  const theirCarets = (state.others?.carets ?? []).filter((c) => c.paragraph === paragraph.id)
  for (const c of theirCarets) cuts.add(clamp(c.offset, len))
  const unwritten = [state.sending, state.pending].filter((u) => u && u.at.paragraph === paragraph.id)
  for (const u of unwritten) cuts.add(clamp(u!.at.offset, len))
  for (const part of partsOf(paragraph.text)) {
    if (part.kind !== 'field') continue
    cuts.add(part.start)
    cuts.add(part.start + 1)
  }

  const points = [...cuts].sort((a, b) => a - b)
  const out: Seg[] = []
  const markers = (at: number) => {
    for (const s of marks) {
      if (s.replacement !== null && clamp(s.end, len) === at) out.push({ kind: 'reply', key: `r${s.id}`, text: s.replacement || '(delete)', id: s.id })
    }
    for (const c of carets) if (c.at === at) out.push({ kind: 'caret', key: `c${c.user}`, text: c.user, color: colorOf(state, c.user) })
    for (const c of theirCarets) if (clamp(c.offset, len) === at) out.push({ kind: 'caret', key: `w${c.key}`, text: c.name, color: c.color })
    for (const preview of previews) if (clamp(preview.start, len) === at) out.push({ kind: 'preview', key: `p${preview.key}`, preview })
    unwritten.forEach((u, i) => {
      if (clamp(u!.at.offset, len) === at) out.push({ kind: 'overlay', key: `o${i}`, text: u!.text, at })
    })
  }
  let run = 0
  let runEnd = paragraph.runs[0]?.[0] ?? 0
  points.forEach((from, i) => {
    markers(from)
    const to = points[i + 1]
    if (to === undefined || to <= from) return
    while (run < paragraph.runs.length && runEnd <= from) runEnd += paragraph.runs[++run]?.[0] ?? Infinity
    const origin = paragraph.runs[run]
    const proposal = marks.find((s) => s.start <= from && s.end >= to && s.end > s.start)
    const zone = zones.find((z) => z.start <= from && z.end >= to)
    const hit = hits.find((h) => h.start <= from && h.end >= to && h.end > h.start)
    const gloss = glossed.find((g) => g.start <= from && g.end >= to && g.end > g.start)
    if (paragraph.text[from] === FIELD_CHAR && to === from + 1) {
      const index = fieldIndex(paragraph.text, from)
      const shown = paragraph.shown?.[index]
      out.push({ kind: 'field', key: `f${from}`, start: from, index, text: shown?.text ?? '', state: shown?.state ?? 'ok', target: fieldTarget(paragraph.fields?.[index]) })
      return
    }
    out.push({
      kind: 'text',
      key: `t${from}`,
      start: from,
      text: paragraph.text.slice(from, to),
      author: origin?.[1] ?? null,
      via: origin?.[2] ?? null,
      proposal: proposal?.id ?? null,
      remark: proposal ? proposal.replacement === null : false,
      zone: zone ? colorOf(state, zone.user) : null,
      zoneOwner: zone?.user ?? null,
      found: hit ? (hit.current ? 'current' : 'match') : null,
      gloss: gloss?.id ?? null,
      glasses: gloss?.glasses ?? null,
      others: STRONGEST.flatMap((kind) => marked.filter((m) => m.kind === kind && m.start <= from && m.end >= to)),
      replaced: previews.some((p) => p.start <= from && p.end >= to),
    })
  })
  return out
}

const hasOverlay = (paragraph: Paragraph) => previewsIn(paragraph.id).length > 0 || [state.sending, state.pending].some((u) => u && u.at.paragraph === paragraph.id)

function title(seg: TextSeg): string | undefined {
  if (seg.via) return t('{author}, from a proposal by {via}', { author: seg.author ?? t('someone'), via: seg.via })
  if (props.authors && seg.author) return t('written by {author}', { author: seg.author })
  if (seg.others[0]) return seg.others[0].says
  return seg.zoneOwner ? t('{author} is writing here', { author: seg.zoneOwner }) : undefined
}

// ------------------------------------------------------------------------------ page <-> model
const paragraphEl = (id: string) => root.value?.querySelector<HTMLElement>(`[data-paragraph="${CSS.escape(id)}"]`) ?? null

/** How many characters of the text (not counting what only the screen shows) lie before a point of the page. A
 * reference is one character, whatever it reads as (step H). */
function textBefore(el: HTMLElement, node: Node, offset: number): number {
  const atom = (node.nodeType === Node.ELEMENT_NODE ? (node as HTMLElement) : node.parentElement)?.closest<HTMLElement>('[data-atom]')
  if (atom && el.contains(atom)) return Number(atom.dataset.off) + 1 // a point inside a reference is after it
  const range = document.createRange()
  range.selectNodeContents(el)
  range.setEnd(node, offset)
  let count = 0
  const walk = (n: Node) => {
    if (n.nodeType === Node.TEXT_NODE) count += (n as Text).data.length
    else if ((n as HTMLElement).hasAttribute?.('data-atom')) count += 1
    else if (!(n as HTMLElement).hasAttribute?.('data-skip')) n.childNodes.forEach(walk)
  }
  walk(range.cloneContents())
  return count
}

/** A point of the page as a place in the text; with `clip`, never behind the end its paragraph has now, which the page may
 *  not show yet. */
function posFromDom(node: Node, offset: number, clip = true): Pos | null {
  const container = root.value
  if (!container || !container.contains(node)) return null
  // a place between the paragraphs: the editor's own, or an empty text between them, where Firefox puts the caret for
  // Ctrl+Home (UX-91). It is the start of what comes next, or the end of the text.
  if (node === container || node.parentNode === container && node.nodeType === Node.TEXT_NODE) {
    const children = [...container.childNodes]
    const next = children.slice(node === container ? offset : children.indexOf(node as ChildNode))
      .flatMap((n) => (n instanceof HTMLElement && n.dataset.paragraph !== undefined ? [n.dataset.paragraph] : []))[0]
    const last = state.paragraphs.at(-1)
    if (next !== undefined) return { paragraph: next, offset: 0 }
    return last ? { paragraph: last.id, offset: last.text.length } : null
  }
  const el = (node.nodeType === Node.ELEMENT_NODE ? (node as HTMLElement) : node.parentElement)?.closest<HTMLElement>('[data-paragraph]')
  if (!el?.dataset.paragraph) return null
  const paragraph = state.paragraphs.find((b) => b.id === el.dataset.paragraph)
  if (!paragraph) return null
  const at = textBefore(el, node, offset)
  return { paragraph: paragraph.id, offset: clip ? Math.min(at, paragraph.text.length) : at }
}

function domPoint(pos: Pos, afterOverlay: boolean): [Node, number] | null {
  const el = paragraphEl(pos.paragraph)
  if (!el) return null
  if (afterOverlay) {
    const overlays = [...el.querySelectorAll<HTMLElement>('[data-overlay]')].filter((o) => Number(o.dataset.at) === pos.offset)
    const last = overlays.at(-1)
    if (last?.firstChild) return [last.firstChild, (last.firstChild as Text).data.length]
  }
  const atom = el.querySelector<HTMLElement>(`[data-atom][data-off="${pos.offset - 1}"]`)
  if (atom?.parentNode) return [atom.parentNode, [...atom.parentNode.childNodes].indexOf(atom) + 1] // right after a reference
  const segs = [...el.querySelectorAll<HTMLElement>('[data-seg]')]
  if (!segs.length) {
    // an empty paragraph: its line is the one of its `<br>`, after the floats of its objects (D1783)
    const br = el.querySelector(':scope > br')
    return [el, br ? [...el.childNodes].indexOf(br) : 0]
  }
  const found = segs.find((s) => pos.offset < Number(s.dataset.off) + (s.textContent?.length ?? 0)) ?? segs.at(-1)!
  // Nothing can be put into words that a preview stands in place of: the caret goes before the preview, or after it.
  if (found.hidden && found.parentNode) {
    const around = [...found.parentNode.childNodes]
    if (pos.offset >= Number(found.dataset.off) + (found.textContent?.length ?? 0)) return [found.parentNode, around.indexOf(found) + 1]
    const preview = [...el.querySelectorAll<HTMLElement>('[data-preview]')].findLast((p) => Number(p.dataset.start) <= pos.offset)
    return [found.parentNode, around.indexOf(preview ?? found)]
  }
  return [found.firstChild!, Math.max(0, Math.min(pos.offset - Number(found.dataset.off), (found.textContent ?? '').length))]
}

// ------------------------------------------------------------------------------ the path of the caret (D1330, D1331, D1780)
/** The tables drawn on the page, by object id: the text hands the caret to them, and they hand it back (`exit`). */
const tableViews = new Map<string, InstanceType<typeof TableView>>()
const tableRef = (id: string) => (el: unknown) => (el ? tableViews.set(id, el as InstanceType<typeof TableView>) : tableViews.delete(id))

/** The paragraphs and the tables after each, as the arrow keys go through them, and which are tables of contents. */
const path = (): PathParagraph[] =>
  state.paragraphs.map((b) => ({ id: b.id, length: b.text.length, tables: tablesAfter(b.id).map((t) => t.object.id), contents: !!b.generated }))

/** The paragraph being made for the caret, and where the caret waits for it. */
let arriving: { making: Promise<unknown>; paragraph: string; offset: number } | null = null

/** An arrow key pressed while the caret waits for its paragraph acts once the caret is in it (UX-109): up and left go
 *  back to what comes before it, right and down have nowhere to go. `false`: the caret waits for nothing. */
function waitsToArrive(event: KeyboardEvent): boolean {
  const at = state.selection?.focus
  if (!arriving || !at || at.paragraph !== arriving.paragraph || at.offset !== arriving.offset) return false
  if (!event.key.startsWith('Arrow')) return false
  event.preventDefault()
  if (event.key === 'ArrowUp' || event.key === 'ArrowLeft') void arriving.making.then((made) => (made ? land(beforeLast(path())) : undefined))
  return true
}

/** Put the caret where `to` says: into a table, at a place in the words, or into a paragraph made for it first. */
async function land(to: Landing | null) {
  if (!to) return
  if (to.kind === 'table') {
    await props.session.flush()
    tableViews.get(to.object)?.enter(to.where)
    return
  }
  if (to.kind === 'text') {
    props.session.setSelection({ paragraph: to.paragraph, offset: to.offset })
    placeSelection() // the page's caret follows now, so that a redraw before the next frame does not take it back
  } else {
    // The keyboard is the words' at once, and the caret at the end of the last of them, so that what is typed before it
    // is there goes into it, not into a table's box or where the caret was. Once it is there the caret follows it,
    // unless the person has gone elsewhere meanwhile (UX-109).
    const last = state.paragraphs.findLast((b) => !b.generated) // the page has no caret in a table of contents
    if (last) props.session.setSelection({ paragraph: last.id, offset: last.text.length })
    focus()
    const making = props.session.addParagraphAfter(to.after)
    arriving = last ? { making, paragraph: last.id, offset: last.text.length } : null
    await making
    arriving = null
    return
  }
  await nextTick()
  focus()
}

/** A table hands the caret back: the arrow keys went past its edge. */
function onTableExit(object: string, side: 'before' | 'after') {
  void land(pastTable(path(), object, side))
}

/** The space below the end of the text: a click there writes at the end (D1782). */
function writeAtEnd() {
  if (!props.session.readOnly) void land(endOfText(path()))
}

/** How far the space below the end of the text is pushed down, so that it begins below the lowest object (D1782):
 *  an object hangs out of the paragraph it hangs from, below the last line of the text. */
const endRoom = ref(0)
const endStrip = ref<HTMLElement | null>(null)
function measureEnd() {
  const strip = endStrip.value
  const layer = root.value?.parentElement
  if (!strip || !layer) return
  const top = strip.getBoundingClientRect().top - endRoom.value // where it would begin without the room
  const lowest = Math.max(top, ...[...layer.querySelectorAll<HTMLElement>('[data-object]')].map((o) => o.getBoundingClientRect().bottom))
  endRoom.value = Math.ceil(lowest - top)
}

/** Whether the caret is on the first or the last line of the paragraph `paragraph` (where an arrow leaves it). */
function onEdgeLine(paragraph: string, which: 'first' | 'last', offset: number, length: number): boolean {
  const el = root.value?.querySelector<HTMLElement>(`[data-paragraph="${CSS.escape(paragraph)}"]`)
  const sel = document.getSelection()
  const caret = sel?.rangeCount ? sel.getRangeAt(0).getClientRects()[0] : undefined
  if (!el || !caret) return which === 'last' ? offset === length : offset === 0 // no line to measure: the ends of the words
  const box = el.getBoundingClientRect()
  const line = parseFloat(getComputedStyle(el).lineHeight) || caret.height || 16
  return which === 'last' ? box.bottom - caret.bottom < line * 0.75 : caret.top - box.top < line * 0.75
}

/** The keys that lead from the words into a table, past a table of contents, to the start of the text (UX-91), or to its
 *  end whatever ends it (D1780); `true` when one did. */
function leadsPastObjects(event: KeyboardEvent): boolean {
  // someone who may only look has no caret in the words, and nothing is made for her (D1780)
  if (event.altKey || event.metaKey || event.shiftKey || props.session.readOnly) return false
  if (event.ctrlKey) {
    if (event.key !== 'End' && event.key !== 'Home') return false
    event.preventDefault()
    if (event.key === 'Home') {
      // Firefox would put the caret before the first paragraph, where the next key acts on nothing (UX-91)
      const first = state.paragraphs.find((b) => !b.generated)
      const unsent = first && state.pending?.at.paragraph === first.id ? paragraphEl(first.id)?.querySelector('[data-overlay]') : null
      const words = unsent && state.pending!.at.offset === 0 ? unsent.firstChild : null
      if (words) document.getSelection()?.collapse(words, 0) // before what was typed and not sent yet (UX-100)
      else if (first) void land({ kind: 'text', paragraph: first.id, offset: 0 })
      return true
    }
    // at once, so that the next key is typed there: words typed just now and not sent yet are drawn at the end of their
    // paragraph, and the caret goes behind them (UX-100); a paragraph to be made sends them first (`run`)
    void land(endOfText(path()))
    return true
  }
  const paragraphs = path()
  if (event.key.startsWith('Arrow')) {
    adoptSelection()
    if (waitsToArrive(event)) return true
  }
  if (!['ArrowDown', 'ArrowUp', 'ArrowRight', 'Backspace'].includes(event.key)) return false
  adoptSelection()
  const sel = state.selection
  if (!sel || sel.anchor.paragraph !== sel.focus.paragraph || sel.anchor.offset !== sel.focus.offset) return false
  const length = state.paragraphs.find((b) => b.id === sel.focus.paragraph)?.text.length ?? 0
  const to = landingFor(event.key, sel.focus, length, paragraphs)
  if (!to) return false
  event.preventDefault()
  void land(to)
  return true
}

/** Where `key` leads from the caret `at` (no selection), into or past a table or a table of contents (D1330, D1784);
 *  `null`: the key is the editor's own. */
function landingFor(key: string, at: Pos, length: number, paragraphs: PathParagraph[]): Landing | null {
  const unsent = !!props.session.state.pending // words typed just now: the caret is not at the place it seems
  if (key === 'Backspace') {
    if (at.offset !== 0 || unsent) return null
    const table = tableAbove(paragraphs, at.paragraph)
    return table ? { kind: 'table', object: table, where: 'lastBox' } : backPastContents(paragraphs, at.paragraph)
  }
  if (key === 'ArrowRight') return at.offset === length && !unsent ? pastContents(paragraphs, at.paragraph) : null
  if (key === 'ArrowDown') {
    if (!onEdgeLine(at.paragraph, 'last', at.offset, length)) return null
    const table = tableBelow(paragraphs, at.paragraph)
    return table ? { kind: 'table', object: table, where: 'first' } : pastContents(paragraphs, at.paragraph)
  }
  const table = tableAbove(paragraphs, at.paragraph) // the up arrow
  return table && onEdgeLine(at.paragraph, 'first', at.offset, length) ? { kind: 'table', object: table, where: 'lastRow' } : null
}

/** The tables that hang from a paragraph, in the order of their anchors (E9.32). */
function tablesAfter(paragraph: string) {
  return props.session
    .objectsIn(paragraph)
    .filter((o) => o.kind === 'table')
    .sort((a, b) => a.anchor.offset - b.anchor.offset)
    .flatMap((object) => {
      const id = pointer(object, 'table')
      const table = id ? state.tables[id] : undefined
      return table ? [{ object, table }] : []
    })
}

function placeSelection() {
  const container = root.value
  const sel = document.getSelection()
  const mine = state.selection
  if (!container || !sel || !mine || composing) return
  if (document.activeElement?.closest('[data-table]')) return // the caret is in a box of a table, not in the words
  if (document.activeElement !== container && !(sel.anchorNode && container.contains(sel.anchorNode))) return
  // Another control has the keyboard (the outline's row, E9.12): putting the page's caret into the words would take it
  // from there. The caret is placed when the words get the keyboard back (`focus`).
  const active = document.activeElement
  if (active && active !== document.body && !container.contains(active)) return
  const same = mine.anchor.paragraph === mine.focus.paragraph && mine.anchor.offset === mine.focus.offset
  const a = domPoint(mine.anchor, same) // a caret goes behind the words not sent yet, at both ends (UX-100)
  const f = domPoint(mine.focus, same)
  if (!a || !f) return
  const there = sel.anchorNode === a[0] && sel.anchorOffset === a[1] && sel.focusNode === f[0] && sel.focusOffset === f[1]
  placed = key(mine.anchor, mine.focus)
  if (!there) sel.setBaseAndExtent(a[0], a[1], f[0], f[1])
  const shown = domSelection()
  standIn = shown && key(...shown) !== placed ? key(...shown) : null
  keepInView(f)
}

/** Scroll so that the caret is visible. */
function keepInView(point: [Node, number]) {
  const box = scroller.value
  if (!box) return
  const range = document.createRange()
  range.setStart(point[0], point[1])
  range.collapse(true)
  // Between two elements (beside a preview) a caret may have no box of its own: the element behind it has.
  const beside = point[0].childNodes[point[1]]
  const rect = range.getClientRects()[0] ?? (beside instanceof Element ? beside : (point[0] as HTMLElement)).getBoundingClientRect?.()
  if (!rect) return
  const view = box.getBoundingClientRect()
  if (rect.bottom > view.bottom - 24) box.scrollTop += rect.bottom - view.bottom + 48
  else if (rect.top < view.top + 24) box.scrollTop -= view.top - rect.top + 48
}

/** What we last put on the page: a page that still shows it has not been touched by the person since. */
let placed: string | null = null
/** What the page reads where we put the caret, when that is another place than hers: hers is in words that someone's
 *  preview covers, so the page can only show it beside the preview. Reading it back is no move of hers, until she
 *  presses a key that moves the caret, or the mouse. */
let standIn: string | null = null
const MOVES = new Set(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'])
const key = (a: Pos, f: Pos): string => `${a.paragraph}:${a.offset}-${f.paragraph}:${f.offset}`

/** Take the selection of the page as the person's. `always`: a click or key was seen; otherwise only if the page
 *  shows something other than what we put there (the model is ahead of the page for a moment after each change). */
/** A point of the page's selection as a place in its paragraph once the words typed but not sent yet are in it
 *  (they are drawn over the paragraph, which does not have them yet), and whether it is in those words and whether
 *  behind them; `null` if the point is not in the text. Only the page knows these places (D1350, UX-100). */
function placeOnceSent(node: Node, offset: number): { pos: Pos; inUnsent: boolean; behind: boolean } | null {
  const pos = posFromDom(node, offset)
  const el = pos && paragraphEl(pos.paragraph)
  if (!pos || !el) return null
  const point = document.createRange()
  point.setStart(node, offset)
  let extra = 0
  let inUnsent = false
  let behind = false
  for (const overlay of el.querySelectorAll<HTMLElement>('[data-overlay]')) {
    const length = overlay.textContent?.length ?? 0
    if (overlay.contains(node)) {
      const index = node.nodeType === Node.TEXT_NODE ? offset : 0
      ;[extra, inUnsent, behind] = [extra + index, true, index >= length]
    } else if (point.comparePoint(overlay.parentNode!, [...overlay.parentNode!.childNodes].indexOf(overlay) + 1) <= 0) {
      extra += length // the words are before the point
    }
  }
  return { pos: { paragraph: pos.paragraph, offset: pos.offset + extra }, inUnsent, behind }
}

/** A caret or selection of the page that reaches into the words not sent yet goes to the session, which selects it
 *  once they are sent. A caret behind them is where the session puts it anyway. */
function selectOnceSent() {
  const sel = document.getSelection()
  if (!props.session.state.pending || !sel?.anchorNode || !sel.focusNode) return
  const anchor = placeOnceSent(sel.anchorNode, sel.anchorOffset)
  const focus = placeOnceSent(sel.focusNode, sel.focusOffset)
  if (!anchor || !focus || !(anchor.inUnsent || focus.inUnsent) || (sel.isCollapsed && focus.behind)) return
  props.session.selectOnceSent(anchor.pos, focus.pos)
}

function adoptSelection(always = false) {
  selectOnceSent()
  const now = domSelection()
  if (!now || key(...now) === standIn || (!always && key(...now) === placed)) return
  placed = key(...now)
  props.session.setSelection(...now)
}

function onSelectionChange() {
  if (!composing) adoptSelection(true)
}

/** The selection of the page as paragraph and offset, `null` if it is not in the text. */
function domSelection(clip = true): [Pos, Pos] | null {
  const sel = document.getSelection()
  if (!sel?.anchorNode || !sel.focusNode) return null
  const a = posFromDom(sel.anchorNode, sel.anchorOffset, clip)
  const f = posFromDom(sel.focusNode, sel.focusOffset, clip)
  return a && f ? [a, f] : null
}

// Drawing the text again can lose the caret (the nodes it sat in are replaced) and the page may not have told us yet
// that the person moved it. So: look before the redraw, take over what the person changed, draw, and put the caret back.
let before: [Pos, Pos] | null = null
onBeforeUpdate(() => {
  // The page still shows the text before the change: a selection typed over may reach behind the end the text has now.
  // Clipped to that end it would look like a move of hers, and the next key would replace the letter just typed.
  const drawn = composing ? null : domSelection(false)
  before = drawn && key(...drawn) !== placed ? domSelection() : null
})

watch(
  () => [state.selection?.anchor.paragraph, state.selection?.anchor.offset, state.selection?.focus.paragraph, state.selection?.focus.offset],
  () => nextTick(placeSelection),
)
onUpdated(() => {
  if (before && key(...before) !== placed && key(...before) !== standIn) props.session.setSelection(...before)
  before = null
  placeSelection()
})
// Where the paragraphs are on the page changes when the text wraps differently, so the objects hanging from them
// (D560) are placed again whenever the text's box changes size, and after a pause when the paragraphs change.
const layoutTick = ref(0)
let watcher: ResizeObserver | null = null
onMounted(() => {
  document.addEventListener('selectionchange', onSelectionChange)
  props.session.setAnchorProvider(firstVisibleParagraph)
  props.session.setSightProvider(visibleParagraphs)
  if (typeof ResizeObserver === 'undefined') return
  watcher = new ResizeObserver(() => layoutTick.value++)
  if (root.value) watcher.observe(root.value)
  if (scroller.value) watcher.observe(scroller.value)
})
onBeforeUnmount(() => {
  document.removeEventListener('selectionchange', onSelectionChange)
  props.session.setAnchorProvider(null)
  props.session.setSightProvider(null)
  watcher?.disconnect()
})
watch(
  () => Object.keys(state.objects).length + state.paragraphs.length,
  () => nextTick(() => layoutTick.value++),
)
watch(renderKey, () => nextTick(() => {
  if (root.value) watcher?.observe(root.value)
  layoutTick.value++
}))

// ------------------------------------------------------------------------------ input
/** Did the event start in a box of a table? Those are fields of their own (`TableView.vue`), not the words. */
const fromTable = (event: Event): boolean => !!(event.target as Element | null)?.closest?.('[data-table]')

function onBeforeInput(event: InputEvent) {
  props.session.clearBack() // the person went on from where a reference took them (D1312)
  if (fromTable(event)) return
  if (composing || event.isComposing) return // the input method is at work: compositionend tells us what came of it
  event.preventDefault()
  adoptSelection() // the page may have moved the caret before it told us
  const session = props.session
  switch (event.inputType) {
    case 'insertText':
    case 'insertReplacementText': {
      const range = event.getTargetRanges?.()[0]
      if (range && event.inputType === 'insertReplacementText') {
        const a = posFromDom(range.startContainer, range.startOffset)
        const f = posFromDom(range.endContainer, range.endOffset)
        if (a && f) session.setSelection(a, f)
      }
      const text = event.data ?? event.dataTransfer?.getData('text/plain') ?? ''
      if (text) session.type(text)
      break
    }
    case 'insertParagraph':
    case 'insertLineBreak':
      void session.newline()
      break
    case 'deleteContentBackward':
    case 'deleteSoftLineBackward':
    case 'deleteHardLineBackward':
      session.deleteBackward()
      break
    case 'deleteWordBackward':
      session.deleteBackward(true)
      break
    case 'deleteContentForward':
    case 'deleteSoftLineForward':
    case 'deleteHardLineForward':
      session.deleteForward()
      break
    case 'deleteWordForward':
      session.deleteForward(true)
      break
    default:
      break // paste and cut have their own events; undo and redo are the workspace's; formatting is not there yet
  }
}

/** Tab and Shift+Tab move a list item one level in or out; anywhere else they are the browser's (focus moves on). */
/** Up on the first line of the text goes to its start, Down on the last line to its end; with Shift the selection
 *  reaches there (D1350). Left to the browser, Firefox puts the caret above the first paragraph, outside the words. */
function keepsCaretInText(event: KeyboardEvent): boolean {
  if ((event.key !== 'ArrowUp' && event.key !== 'ArrowDown') || event.ctrlKey || event.altKey || event.metaKey) return false
  const up = event.key === 'ArrowUp'
  const edge = up ? state.paragraphs[0] : state.paragraphs.at(-1)
  if (!edge) return false
  adoptSelection()
  const sel = state.selection
  if (!sel || sel.focus.paragraph !== edge.id) return false
  const unsent = props.session.state.pending?.text.length ?? 0
  if (!onEdgeLine(edge.id, up ? 'first' : 'last', sel.focus.offset, edge.text.length + unsent)) return false
  event.preventDefault()
  void (async () => {
    // words held back until they are sent are in the paragraph before its end is worked out; a device's text has them already
    if (unsent) await props.session.flush()
    const length = state.paragraphs.find((b) => b.id === edge.id)?.text.length ?? 0
    const to = { paragraph: edge.id, offset: up ? 0 : length }
    props.session.setSelection(event.shiftKey ? (state.selection?.anchor ?? to) : to, to)
    placeSelection()
  })()
  return true
}

function onKeydown(event: KeyboardEvent) {
  if (MOVES.has(event.key)) standIn = null
  if (fromTable(event) || composing || leadsPastObjects(event) || keepsCaretInText(event)) return
  if (event.key !== 'Tab' || event.ctrlKey || event.altKey || event.metaKey) return
  adoptSelection()
  if (props.session.tab(event.shiftKey)) event.preventDefault()
}

function onCompositionStart(event: CompositionEvent) {
  if (fromTable(event)) return
  adoptSelection() // the page may have moved the caret before it told us
  void props.session.flush()
  composing = true
}

async function onCompositionEnd(event: CompositionEvent) {
  if (fromTable(event)) return
  const typing = document.activeElement === root.value
  renderKey.value++ // throw away what the browser put on the page by itself
  await nextTick()
  composing = false // only now: until then the page's caret is behind what the browser put there
  if (typing) root.value?.focus() // the text is drawn in a new element, which does not have the keyboard
  if (event.data) props.session.type(event.data)
  placeSelection()
}

function onPaste(event: ClipboardEvent) {
  if (fromTable(event)) return
  event.preventDefault()
  adoptSelection()
  const text = event.clipboardData?.getData('text/plain')
  if (!text) return
  const at = props.session.state.selection?.focus
  // a whole fenced block (```latex … ```) is a container, not words (D560)
  if (at && text.trimStart().startsWith('`')) {
    void props.session.pasteFence(text, at).then((made) => made ?? props.session.paste(text))
    return
  }
  props.session.paste(text)
}

function onCut(event: ClipboardEvent) {
  if (fromTable(event)) return
  event.preventDefault()
  adoptSelection()
  const text = props.session.cut()
  if (text) event.clipboardData?.setData('text/plain', text)
}

function onCopy(event: ClipboardEvent) {
  if (fromTable(event)) return
  adoptSelection()
  const text = props.session.selectedText()
  if (!text) return
  event.preventDefault()
  event.clipboardData?.setData('text/plain', text)
}

/** A press on a preview: its words are not in the text, so the caret goes to the nearer end of those it replaces. */
function onMousedown(event: MouseEvent) {
  standIn = null
  const pressed = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-preview]') : null
  const preview = pressed && state.others?.previews.find((p) => p.key === pressed.dataset.preview)
  if (!preview || event.button !== 0) return
  event.preventDefault()
  const point = document.caretPositionFromPoint?.(event.clientX, event.clientY)
  const part = point?.offsetNode.parentElement?.closest<HTMLElement>('[data-before]')
  const units = part && point ? Number(part.dataset.before) + point.offset : 0
  props.session.setSelection({ paragraph: preview.paragraph, offset: clickedInPreview(preview, units) })
  focus()
}

function onClick(event: MouseEvent) {
  props.session.clearBack() // a click in the text is a person going on from here (D1312)
  const mark = (event.target as HTMLElement).closest<HTMLElement>('[data-proposal]')
  if (mark?.dataset.proposal) emit('proposal', mark.dataset.proposal)
}

/** A press anywhere but on an object, and the caret coming into the text, let go of the selected object: it was
 * selected by pointing at it, and the person has now turned to the words (its outline would otherwise stay). */
function letGoOfObject(event: Event) {
  if (state.selectedObject && letsGoOfObject(event.target as HTMLElement | null)) props.session.selectObject(null)
}

/** The top-left corner, on the screen, of the character `place` is in front of: where an object anchored there
 * hangs (D907 prints it at the same place). A paragraph with nothing to measure — no words — gives its own corner. */
function liveSpot(place: Pos): { left: number; top: number } | null {
  const el = paragraphEl(place.paragraph)
  if (!el) return null
  const at = domPoint(place, false)
  if (at) {
    const range = document.createRange()
    range.setStart(at[0], at[1])
    range.collapse(true)
    const rect = [...range.getClientRects()].find((r) => r.height > 0) ?? range.getBoundingClientRect()
    if (rect.height > 0) return { left: rect.left, top: rect.top }
  }
  const box = el.getBoundingClientRect()
  return { left: box.left, top: box.top }
}

/** Where an object hangs: the place measured when the words were made to go round the objects (below), for an object
 * the words go round, else the place the words have now. With `moved`, the place the object `moved` would hang at if it
 * hung from `place`: measured as `measureFloats` will measure it, with its own room and the room of every object after
 * `place` out of the lines (else a drop measured against its own room lands elsewhere once that room moves, UX-128). */
function spotOf(place: Pos, moved?: string): { left: number; top: number } | null {
  if (moved) return withoutRoom(moved, place, () => liveSpot(place))
  const kept = wrapSpots.get(`${place.paragraph}:${place.offset}`)
  if (!kept || !root.value) return liveSpot(place)
  const at = root.value.getBoundingClientRect() // (kept from the top left of the text, which the page scrolls)
  return { left: at.left + kept.left, top: at.top + kept.top }
}

/** Page view shows the text on its page: as wide as the paper lies, with the document's margins (D904), so that its
 * lines break as the printed page's do and an object stands where it is printed. */
const pageCss = computed((): Record<string, string> => {
  const page = state.page
  if (props.view !== 'page' || !page) return {}
  const px = (mpt: number) => `${mpt / 750}px`
  const [top, right, bottom, left] = page.margins
  const [wide, tall] = page.orientation === 'landscape' ? [page.height, page.width] : [page.width, page.height]
  return { width: px(wide), minHeight: px(tall), padding: `${px(top)} ${px(right)} ${px(bottom)} ${px(left)}` }
})

// ------------------------------------------------------------------------------ the words go round an object
// The browser makes the lines, so an object that takes room from them (*around*, *above and below*, D1061) is told to it
// by a box that floats in the paragraph where the band print keeps free round it starts (CODE-64, D1068, D1705; the
// printed pages are laid out by the engine instead, D1062), round the box that holds the object turned (D1704). The
// boxes are measured one after the other, in the order of the text, each with those before it in place and itself out
// of it, so that nothing is measured against its own box and the same text always gives the same boxes.
/** The objects the words go round, in the order of the text. */
const hung = computed<Hung[]>(() => {
  const order = new Map(state.paragraphs.map((b, at) => [b.id, at]))
  const out: Hung[] = []
  for (const o of Object.values(state.objects)) {
    if (!('holder' in o.anchor) || !takesRoom(wrapOf(o.anchor).wrap)) continue
    const place = props.session.placeOf(o)
    if (place) out.push({ id: o.id, paragraph: place.paragraph, offset: place.offset, ...wrapOf(o.anchor), dx: o.anchor.dx, dy: o.anchor.dy, w: o.w, h: o.h, rotation: o.rotation })
  }
  return out.sort((a, b) => (order.get(a.paragraph) ?? 0) - (order.get(b.paragraph) ?? 0) || a.offset - b.offset || a.id.localeCompare(b.id))
})
/** The paragraph each object's room is put in, as last measured (D1705); until then the one it hangs from. */
const wrapHosts = shallowRef<Record<string, string>>({})
const wrapSlots = (paragraph: string) => hung.value.filter((h) => (wrapHosts.value[h.id] ?? h.paragraph) === paragraph).map((h) => h.id)
/** The paragraph an object hangs from, which its room need not be put in (D1705). */
const hangsFrom = (id: string) => hung.value.find((h) => h.id === id)?.paragraph
const wrapFloats = shallowRef<Record<string, WrapFloat>>({})
/** Where each object the words go round hangs, from the top left of the text (the page scrolls; this does not). */
const wrapSpots = new Map<string, { left: number; top: number }>()
const wrapVersion = ref(0)
const floatOf = (id: string) => floatStyle(wrapFloats.value[id])
/** `read`, with the room of `moved` and of every object that hangs after `place` out of the lines (as `measureFloats`
 * measures an object: those before it in place, itself and those after out). Put back at once, before the browser
 * draws. */
function withoutRoom<T>(moved: string, place: Pos, read: () => T): T {
  const order = new Map(state.paragraphs.map((b, at) => [b.id, at]))
  const after = (h: Hung) => ((order.get(h.paragraph) ?? 0) - (order.get(place.paragraph) ?? 0) || h.offset - place.offset) > 0
  const out = new Set([moved, ...hung.value.filter(after).map((h) => h.id)])
  const boxes = [...(root.value?.querySelectorAll<HTMLElement>('[data-wrap-float]') ?? [])].filter((el) => out.has(el.dataset.for ?? ''))
  const kept = boxes.map((el) => el.style.display)
  boxes.forEach((el) => (el.style.display = 'none'))
  try {
    return read()
  } finally {
    boxes.forEach((el, i) => (el.style.display = kept[i]!))
  }
}
/** What decides how the words go round the objects; when it changes, they are measured again. */
const wrapKey = computed(() => JSON.stringify(hung.value))

/** The page as the lines are now, for `measureFloats`: the paragraphs and the boxes of the floats in the DOM. */
function pageOfWords(host: HTMLElement): WrapPage {
  const origin = () => {
    const r = host.getBoundingClientRect()
    return { left: r.left, top: r.top }
  }
  const boxes = new Map([...host.querySelectorAll<HTMLElement>('[data-wrap-float]')].map((el) => [el.dataset.for ?? '', el]))
  const length = (css: CSSStyleDeclaration, ...names: string[]) => names.reduce((sum, name) => sum + (parseFloat(css.getPropertyValue(name)) || 0), 0)
  const paragraphOf = (paragraph: string) => {
    const el = paragraphEl(paragraph)
    if (!el) return null
    const r = el.getBoundingClientRect()
    const css = getComputedStyle(el)
    return {
      left: r.left + length(css, 'padding-left', 'border-left-width'),
      top: r.top + length(css, 'padding-top', 'border-top-width'),
      width: r.width - length(css, 'padding-left', 'padding-right', 'border-left-width', 'border-right-width'),
    }
  }
  return {
    clear: () => boxes.forEach((el) => (el.style.display = 'none')),
    origin,
    column: () => {
      const r = host.getBoundingClientRect()
      const css = getComputedStyle(host)
      return columnOf({ left: r.left, top: r.top, width: r.width, height: r.height }, parseFloat(css.paddingLeft) || 0, parseFloat(css.paddingRight) || 0)
    },
    spotOf: (paragraph, offset) => liveSpot({ paragraph, offset }),
    paragraphOf,
    hostOf: (top) => {
      // the paragraphs that carry the boxes of the room (a table of contents does not)
      const hosts = [...host.querySelectorAll<HTMLElement>('.para[data-paragraph]:not(.toc)')]
      const at = hosts.findLast((el) => (paragraphOf(el.dataset.paragraph!)?.top ?? Infinity) <= top) ?? hosts[0]
      return at?.dataset.paragraph ?? null
    },
    put: (id, f, paragraph) => {
      const el = boxes.get(id)
      if (!el) return f
      el.style.display = ''
      if (!f) return null
      Object.assign(el.style, floatStyle(f))
      // a float that meets one put before in this paragraph is moved down by the browser: the band still starts where
      // it did, so the box is shortened from the top by as much (D1705); in another paragraph (not moved there yet)
      // the next measuring puts it right
      const top = paragraphOf(paragraph)?.top
      const pushed = el.closest('[data-paragraph]') === paragraphEl(paragraph) && top !== undefined ? el.getBoundingClientRect().top - top : 0
      if (pushed <= 0) return f
      const shortened = { ...f, top: Math.max(0, f.top - pushed), height: f.height - Math.max(0, pushed - f.top) }
      if (shortened.height <= 0) {
        el.style.display = 'none'
        return null
      }
      Object.assign(el.style, floatStyle(shortened))
      return shortened
    },
  }
}

/** How often in a row the boxes were measured in another paragraph than the one they were in: each time the boxes are
 * put where they belong and measured again, and each measuring puts one more right, so this never needs more than one
 * more than there are objects. */
let rehosted = 0
function measureWrap() {
  const host = root.value
  if (!host) return
  const { floats, hosts, spots } = measureFloats(hung.value, pageOfWords(host))
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)
  const moved = !same(hosts, wrapHosts.value) && rehosted <= hung.value.length
  rehosted = moved ? rehosted + 1 : 0
  if (moved) {
    wrapHosts.value = hosts
    void nextTick(() => layoutTick.value++)
  }
  if (same(floats, wrapFloats.value) && same([...wrapSpots.entries()], [...spots.entries()])) return
  wrapSpots.clear()
  for (const [key, spot] of spots) wrapSpots.set(key, spot)
  wrapFloats.value = floats
  wrapVersion.value++
}
watch(wrapKey, () => {
  rehosted = 0
  void nextTick(() => layoutTick.value++)
})
watch(layoutTick, measureWrap, { flush: 'post' })
watch([layoutTick, wrapVersion], measureEnd, { flush: 'post' })

function focus() {
  root.value?.focus()
  placeSelection()
}

/** The right button or the menu key: the style menu opens where the person pointed, or at the caret. */
function onContextMenu(event: MouseEvent) {
  if (event.shiftKey && event.clientX !== 0) return // Shift + right button: the browser's own menu (spelling, copy link…), as everywhere
  // A floating object and a table have a menu of their own (D1225, D1224): the press is theirs, it never reaches the
  // words below, so no paragraph menu opens here. They take it from here: this capture handler only steps aside.
  if ((event.target as Element | null)?.closest?.('[data-object]')) return
  event.preventDefault()
  const atom = (event.target as HTMLElement).closest<HTMLElement>('[data-atom]')
  const at = atom?.closest<HTMLElement>('[data-paragraph]')?.dataset.paragraph
  if (atom && at) {
    // on a reference: its own menu (Show As, Go to Target, Remove), mock-up C
    props.session.setSelection({ paragraph: at, offset: Number(atom.dataset.off) }, { paragraph: at, offset: Number(atom.dataset.off) + 1 })
    emit('reference-menu', { paragraph: at, index: Number(atom.dataset.field), x: event.clientX, y: event.clientY })
    return
  }
  adoptSelection(true)
  const keyboard = event.clientX === 0 && event.clientY === 0
  const rect = keyboard ? document.getSelection()?.rangeCount ? document.getSelection()!.getRangeAt(0).getClientRects()[0] : undefined : undefined
  const gloss = keyboard ? undefined : (event.target as HTMLElement).closest<HTMLElement>('[data-gloss]')?.dataset.gloss
  emit('style-menu', rect ? { x: rect.left, y: rect.bottom + 6 } : { x: event.clientX, y: event.clientY, gloss })
}

/** The place of the text nearest a point of the screen (where a dropped object hangs, D1023): the paragraph by its
 * height, and within it the character the browser says the point is over; the start of the paragraph where the point
 * is not over its words. The object layers are let through for a moment, so that the words under a dragged object answer. */
function placeAt(x: number, y: number): Pos | null {
  const paragraphs = [...(root.value?.querySelectorAll<HTMLElement>('[data-paragraph]') ?? [])].map((el) => {
    const r = el.getBoundingClientRect()
    return { id: el.dataset.paragraph!, top: r.top, bottom: r.bottom }
  })
  const id = nearestParagraph(paragraphs, y)
  const el = id ? paragraphEl(id) : null
  if (!id || !el) return null
  const r = el.getBoundingClientRect()
  if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) {
    const layers = [...(scroller.value?.querySelectorAll<HTMLElement>('[data-testid^="object-layer"]') ?? [])]
    const kept = layers.map((l) => l.style.visibility)
    layers.forEach((l) => (l.style.visibility = 'hidden'))
    try {
      const hit = document.caretPositionFromPoint?.(x, y)
      const found = hit ? ([hit.offsetNode, hit.offset] as const) : null
      const pos = found && el.contains(found[0]) ? posFromDom(found[0], found[1]) : null
      if (pos && pos.paragraph === id) return pos
    } finally {
      layers.forEach((l, i) => (l.style.visibility = kept[i]!))
    }
  }
  return { paragraph: id, offset: 0 }
}

/** Where the caret is on the window (to open the style menu from the keyboard or a menu). */
function caretPoint(): { x: number; y: number } {
  const range = document.getSelection()?.rangeCount ? document.getSelection()!.getRangeAt(0) : null
  const rect = range?.getClientRects()[0] ?? range?.getBoundingClientRect()
  const box = scroller.value?.getBoundingClientRect()
  if (rect && (rect.width || rect.height || rect.top)) return { x: rect.left, y: rect.bottom + 6 }
  return { x: (box?.left ?? 0) + 60, y: (box?.top ?? 0) + 60 }
}

/** What a screen reader says for a reference: what it points at and reads as, or that it is missing. */
function referenceLabel(seg: FieldSeg): string {
  if (seg.state === 'broken') return t('missing reference')
  return t('Reference to {what}', { what: seg.text || t('a page') })
}
function referenceTitle(seg: FieldSeg): string {
  if (seg.state === 'broken') return t('What this reference points at was deleted')
  if (seg.state === 'page') return props.pages?.get(seg.target) ? t('Ctrl+click to go there') : t('The page is known in Page view and when printing')
  return t('Ctrl+click to go there')
}
/** Ctrl+click on a reference goes to what it points at (mock-up D); a plain click puts the caret after it. */
function onReferenceClick(event: MouseEvent, seg: FieldSeg) {
  if (!(event.ctrlKey || event.metaKey) || seg.state === 'broken') return
  event.preventDefault()
  goTo(seg.target)
}

/** Follow an entry of a table of contents: the caret goes to the start of its heading (E9.31). */
function goTo(target: string) {
  if (showAt(target)) focus()
}

/** Put the caret at the start of the paragraph `target` and scroll it into view, leaving the keyboard where it is (the
 * outline's row keeps it, E9.12). `false` for a target that is no paragraph of the text. */
function showAt(target: string): boolean {
  if (!state.paragraphs.some((b) => b.id === target)) return false // a reference to an object or a slide: nothing to scroll to here
  props.session.setSelection({ paragraph: target, offset: 0 })
  scrollToParagraph(target)
  return true
}

/** The page a table's entry leads to, in Page view once the text is laid out (step F); `null` in flow, which has no
 * pages, and for a table that shows none. */
function pageOf(paragraph: Paragraph, target: string): number | null {
  return (paragraph.generated?.places && props.pages?.get(target)) || null
}

/** What a table's chip says: what it is and the levels it lists. */
function chipOf(paragraph: Paragraph): string {
  const g = paragraph.generated!
  const levels = g.first === g.last ? t('level {n}', { n: g.first }) : t('levels {first}–{last}', { first: g.first, last: g.last })
  return `${t('Table of contents')} · ${levels}`
}

/** Show a paragraph (a search found something in an object that hangs from it) without moving the caret. */
function scrollToParagraph(id: string) {
  paragraphEl(id)?.scrollIntoView({ block: 'center', behavior: 'smooth' })
}

/** The paragraphs in sight, in the order of the text: what `#` in the chat offers of those with worked-out names. */
function visibleParagraphs(): string[] {
  const sight = scroller.value?.getBoundingClientRect()
  if (!sight) return []
  const seen: string[] = []
  for (const el of root.value?.querySelectorAll<HTMLElement>('[data-paragraph]') ?? []) {
    const box = el.getBoundingClientRect()
    if (box.bottom > sight.top && box.top < sight.bottom && el.dataset.paragraph) seen.push(el.dataset.paragraph)
  }
  return seen
}

/** The paragraph at the top of what is in sight: where the person was, for "Back where I was" (D1312). */
function firstVisibleParagraph(): string | null {
  const top = scroller.value?.getBoundingClientRect().top ?? 0
  for (const el of root.value?.querySelectorAll<HTMLElement>('[data-paragraph]') ?? []) {
    if (el.getBoundingClientRect().bottom > top) return el.dataset.paragraph ?? null
  }
  return null
}
watch(
  () => props.session.state.scrollBack,
  (back) => {
    if (back) paragraphEl(back.anchor)?.scrollIntoView({ block: 'start', behavior: 'smooth' })
  },
)

// A reference in the chat that points at a paragraph marks it (D554); one that points at something hanging from a paragraph
// brings the paragraph into view.
usePointed(props.session.state, root, (id) => `[data-paragraph="${CSS.escape(id)}"]`)
watch(
  () => props.session.state.pointed,
  (pointed) => {
    if (pointed?.holder) scrollToParagraph(pointed.holder)
  },
)

// The match being looked at comes into view; the caret stays where it was, so that a person can go on typing.
watch(
  () => props.marks?.findIndex((m) => m.current) ?? -1,
  async (index) => {
    if (index < 0) return
    await nextTick()
    root.value?.querySelector<HTMLElement>('[data-found="current"]')?.scrollIntoView({ block: 'center', behavior: 'smooth' })
  },
)

function scrollToProposal(id: string) {
  const mark = root.value?.querySelector<HTMLElement>(`[data-proposal="${CSS.escape(id)}"]`)
  mark?.scrollIntoView({ block: 'center', behavior: 'smooth' })
}

/** Take over where the caret is on the page right now. The page tells us of a move only a moment later (`selectionchange`
 *  is queued), so a command that works at the caret and opens a dialog first asks for this before the dialog takes the
 *  focus away: otherwise it acts where the caret was a moment ago. */
function syncCaret() {
  adoptSelection(true)
}
/** A note's pin is still in the text: its paragraph is there and has its words (D1108). */
function pinAlive(pin: { element: string; quote: string | null }): boolean {
  const found = props.session.state.paragraphs.find((p) => p.id === pin.element)
  return !!found && (pin.quote === null || found.text.includes(pin.quote))
}

/** Where a gloss's words are on the screen, for its popover: below the start of its first piece, or of its paragraph
 * for a gloss over all of it (E17.7); `null` when it is not drawn. */
function glossPoint(id: string, paragraph?: string): { x: number; y: number } | null {
  const el = root.value?.querySelector<HTMLElement>(`[data-gloss="${CSS.escape(id)}"]`) ?? (paragraph ? paragraphEl(paragraph) : null)
  if (!el) return null
  const r = el.getBoundingClientRect()
  return { x: r.left, y: r.bottom + 4 }
}

/** The pointer came to rest on a glossed word: open its gloss there after a moment, so that passing over a word does
 * not (D1851). */
let resting: ReturnType<typeof setTimeout> | null = null
const GLOSS_REST_MS = 350
function onGlossHover(event: MouseEvent) {
  if (resting) clearTimeout(resting)
  resting = null
  const id = (event.target as HTMLElement | null)?.closest?.<HTMLElement>('[data-gloss]')?.dataset.gloss
  if (!id) return
  resting = setTimeout(() => {
    resting = null
    const at = glossPoint(id)
    if (at) emit('gloss', { id, ...at })
  }, GLOSS_REST_MS)
}
function onGlossLeave() {
  if (resting) clearTimeout(resting)
  resting = null
}
onBeforeUnmount(onGlossLeave)

/** The two layers of objects, behind the words and over them: Rotate By… opens in the one that draws its object. */
const behindLayer = ref<InstanceType<typeof TextObjectLayer> | null>(null)
const overLayer = ref<InstanceType<typeof TextObjectLayer> | null>(null)
/** Format ▸ Rotate By… for object `id` (the selected one), beside it unless a place is given. */
function openRotateBy(id: string | null = props.session.state.selectedObject, at?: { x: number; y: number }) {
  const layer = [behindLayer.value, overLayer.value].find((l) => id && l?.holds(id))
  layer?.openRotateBy(id, at)
}

defineExpose({ focus, scrollToProposal, scrollToParagraph, caretPoint, goTo, showAt, syncCaret, glossPoint, openRotateBy })
</script>

<template>
  <div ref="scroller" class="scroller" :class="view" data-testid="text-scroller" @contextmenu.capture="onContextMenu" @pointerdown.capture="letGoOfObject" @focusin="letGoOfObject">
    <div class="sheet" :style="pageCss">
      <TextObjectLayer ref="behindLayer" behind :session="session" :host="root" :tick="layoutTick + wrapVersion" :spot-of="spotOf" :place-at="placeAt" @menu="emit('object-menu', $event)" @leave="focus()" />
      <div
        :key="renderKey"
        ref="root"
        class="doc"
        :class="{ authors }"
        :contenteditable="!session.readOnly"
        role="textbox"
        aria-multiline="true"
        :aria-label="t('the text')"
        :aria-readonly="session.readOnly"
        :aria-busy="state.textReady === undefined ? undefined : !state.textReady"
        spellcheck="false"
        data-testid="text"
        @mouseover="onGlossHover"
        @mouseleave="onGlossLeave"
        @beforeinput="onBeforeInput"
        @keydown="onKeydown"
        @compositionstart="onCompositionStart"
        @compositionend="onCompositionEnd"
        @paste="onPaste"
        @cut="onCut"
        @copy="onCopy"
        @mousedown="onMousedown"
        @click="onClick"
        @drop.prevent
        @dragstart.prevent
        @blur="session.flush()"
      >
        <template v-for="(paragraph, at) in state.paragraphs" :key="`${paragraph.id}:${paragraph.generated ? 'nav' : tagOf(paragraph.style)}`">
        <!-- a table of contents (E9.31): a navigation landmark of links, not text; the caret steps over it -->
        <nav
          v-if="paragraph.generated"
          class="para toc"
          :class="[`st-${paragraph.style}`, { picked: state.selection?.focus.paragraph === paragraph.id }, replayClass(paragraph.id)]"
          contenteditable="false"
          :data-paragraph="paragraph.id"
          :aria-label="t('Table of contents')"
          data-testid="contents"
          @keydown.stop
        >
          <a
            v-for="entry in paragraph.entries ?? []"
            :key="entry.target"
            data-skip
            class="toc-entry"
            :class="`st-${entry.style}`"
            :style="cssOf(entry.style)"
            :href="`#${entry.target}`"
            @click.prevent.stop="goTo(entry.target)"
            ><span v-if="entry.number" class="toc-number">{{ entry.number }}</span><span class="toc-words">{{ entry.text }}</span
            ><template v-if="pageOf(paragraph, entry.target)"
              ><span class="toc-leader" :style="leaderCss(paragraph.generated.leader)" aria-hidden="true" /><span class="toc-page">{{ pageOf(paragraph, entry.target) }}</span></template
            ></a
          >
          <p v-if="!paragraph.entries?.length" data-skip class="toc-empty">{{ t('No headings yet: the table lists them as they are written.') }}</p>
          <button type="button" data-skip class="toc-chip" data-testid="contents-chip" @click.stop="emit('contents', paragraph.id)">
            {{ chipOf(paragraph) }} · {{ t('Options…') }}
          </button>
        </nav>
        <component
          :is="tagOf(paragraph.style)"
          v-else
          class="para"
          :class="[`st-${paragraph.style}`, { item: paragraph.item, numbered: !paragraph.item && paragraph.label }, replayClass(paragraph.id)]"
          :style="{ ...cssOf(paragraph.style), ...layoutOf(at) }"
          v-bind="headingOf(paragraph.style)"
          :data-paragraph="paragraph.id"
          :data-marker="paragraph.label?.marker"
        >
          <span
            v-for="id in wrapSlots(paragraph.id)"
            :key="`float-${id}`"
            data-skip
            data-wrap-float
            :data-for="id"
            :data-hangs-from="hangsFrom(id)"
            contenteditable="false"
            aria-hidden="true"
            class="wrap-float"
            :style="floatOf(id)"
          />
          <template v-for="seg in segmentsOf(paragraph)" :key="seg.key">
            <span
              v-if="seg.kind === 'text'"
              data-seg
              :data-off="seg.start"
              :data-proposal="seg.proposal ?? undefined"
              :data-found="seg.found ?? undefined"
              :data-gloss="seg.gloss ?? undefined"
              class="seg"
              :class="[{ by: authors && seg.author, via: authors && seg.via, proposal: seg.proposal, remark: seg.remark, hot: seg.proposal && seg.proposal === active, zone: seg.zone, found: seg.found, now: seg.found === 'current', gloss: seg.gloss }, seg.glasses ? `gloss-${seg.glasses}` : '', ...seg.others.map((m) => `theirs-${m.kind}`)]"
              :style="{ '--a': seg.author ? colorOf(state, seg.author) : undefined, '--c': seg.zone ?? seg.others[0]?.color }"
              :title="title(seg)"
              :aria-description="seg.others[0]?.says"
              :hidden="seg.replaced || undefined"
              >{{ seg.text }}</span
            >
            <span
              v-else-if="seg.kind === 'field'"
              data-atom
              :data-off="seg.start"
              :data-field="seg.index"
              :data-thing="seg.target"
              contenteditable="false"
              class="ref"
              :class="seg.state"
              role="link"
              :aria-label="referenceLabel(seg)"
              :title="referenceTitle(seg)"
              @click="onReferenceClick($event, seg)"
              ><template v-if="seg.state === 'broken'">⚠ {{ t('missing reference') }}</template><template v-else-if="seg.state === 'page'">{{ pages?.get(seg.target) ?? '#' }}</template><template v-else>{{ seg.text || '#' }}</template></span
            >
            <span v-else-if="seg.kind === 'overlay'" data-skip data-overlay :data-at="seg.at" class="overlay" :style="{ '--a': colorOf(state, state.me.user) }">{{ seg.text }}</span>
            <span
              v-else-if="seg.kind === 'preview'"
              data-skip
              :data-preview="seg.preview.key"
              :data-start="seg.preview.start"
              contenteditable="false"
              class="theirs-held"
              :style="{ '--c': seg.preview.color }"
              :title="seg.preview.says"
              :aria-description="seg.preview.says"
              ><span data-before="0">{{ seg.preview.text.slice(0, seg.preview.caret) }}</span
              ><span class="peer-caret" :style="{ '--c': seg.preview.color }"><i aria-hidden="true" /><b aria-hidden="true">{{ seg.preview.name }}</b></span
              ><span :data-before="seg.preview.caret">{{ seg.preview.text.slice(seg.preview.caret) }}</span></span
            >
            <span v-else-if="seg.kind === 'reply'" data-skip contenteditable="false" class="reply" :data-proposal="seg.id" :class="{ hot: seg.id === active }" @click.stop="emit('proposal', seg.id!)">{{ seg.text }}</span>
            <span v-else data-skip contenteditable="false" class="peer-caret" :style="{ '--c': seg.color }"><i aria-hidden="true" /><b aria-hidden="true">{{ seg.text }}</b></span>
          </template>
          <!-- an empty paragraph's line cannot sit beside an object the words go above and below: it goes below it (D1783),
               also where the room hangs in a paragraph above this one (D1705) -->
          <span v-if="!paragraph.text && hung.length" data-skip contenteditable="false" aria-hidden="true" class="line-holder" />
          <br v-if="!paragraph.text && !hasOverlay(paragraph)" data-skip >
        </component>
        <!-- the tables that hang from this paragraph, in the flow after it (E9.32): a real table, boxes edited in place -->
        <TableView
          v-for="shown in tablesAfter(paragraph.id)"
          :key="shown.object.id"
          :ref="tableRef(shown.object.id)"
          :session="session"
          :object="shown.object"
          :table="shown.table"
          @options="emit('table-options', $event)"
          @menu="emit('object-menu', $event)"
          @leave="focus()"
          @exit="onTableExit(shown.object.id, $event)"
        />
        </template>
        <!-- below the end of the text, and below the lowest object: a click there writes at the end (D1782); the keys get there too, so it is hidden from a screen reader -->
        <div v-if="!session.readOnly" ref="endStrip" class="after-end" :style="{ marginTop: `${endRoom}px` }" data-skip contenteditable="false" aria-hidden="true" data-testid="after-end" @mousedown.prevent="writeAtEnd" />
      </div>
      <TextObjectLayer ref="overLayer" :session="session" :host="root" :tick="layoutTick + wrapVersion" :spot-of="spotOf" :place-at="placeAt" @menu="emit('object-menu', $event)" @leave="focus()" />
      <!-- her pinned notes, beside their paragraphs: from her own scrapbook, for her eyes only (E16.7, D1108) -->
      <ScrapbookFlags v-if="session.state.me.role !== 'viewer'" :session="session" :host="root" :tick="layoutTick + wrapVersion" :alive="pinAlive" />
      <!-- her glosses' ticks in the margin: a stop for Alt+F7 and the screen reader each, hers alone (E17.6, D1851) -->
      <GlossMargin v-if="glosses?.length" :glosses="glosses" :host="root" :tick="layoutTick + wrapVersion" @open="emit('gloss', $event)" />
    </div>
  </div>
</template>

<style scoped>
.scroller {
  overflow: auto;
  min-height: 0;
  background: var(--page);
}
.sheet {
  position: relative; /* the object layer floats over it (D560) */
  margin: 0 auto;
  padding: 36px 40px 160px;
  max-width: 820px;
}
.scroller.page {
  background: color-mix(in srgb, var(--ink) 7%, var(--paper));
  padding: 28px 0;
}
.scroller.page .sheet {
  /* a Letter page with an inch of margin until the document's page is known; then its own (`pageCss`) */
  width: 816px;
  max-width: calc(100% - 32px);
  min-height: 1056px;
  padding: 96px 96px 120px;
  background: var(--surface);
  box-shadow: var(--shadow);
  border-radius: 2px;
}
.doc {
  position: relative; /* over the layer of the objects behind the words, under the one over them (TextObjectLayer.vue) */
  z-index: 1;
  outline: none;
  font: 400 16.5px/1.75 var(--font-ui);
  color: var(--text);
  white-space: pre-wrap;
  word-wrap: break-word;
  min-height: 12rem;
  caret-color: var(--app);
}
.doc :deep(.para) {
  margin: 0 0 0.9em;
}

/* the room an object takes from the lines (CODE-64): a box that only the lines notice. It floats to a side of its
   paragraph, its size and place come inline from `measureWrap`. */
.doc :deep(.wrap-float) {
  display: block;
  margin: 0;
  padding: 0;
  pointer-events: none;
  user-select: none;
}

/* a list item: the marker is drawn, not typed, in the gutter before the text (E9.21). It is not part of the text, so
   selection, copy, find and the caret never see it. */
/* its padding and the gap to the next item come inline from `itemLayout`, after the style's own CSS */
.doc :deep(.para.item) {
  position: relative;
}
.doc :deep(.para.item[data-marker]::before) {
  content: attr(data-marker);
  position: absolute;
  left: var(--item-left);
  width: var(--item-step);
  box-sizing: border-box;
  padding-right: var(--marker-gap); /* MARKER_GAP_EM of the layout library: the printed pages use the same */
  text-align: right;
  white-space: nowrap;
  font-weight: 400;
  font-style: normal;
  user-select: none;
  pointer-events: none;
}

/* a numbered heading (E9.22): its number, derived from its style, hangs before it in its own look, a marker gap away
   (as the printed pages draw it). Like a list marker it is never part of the text. */
.doc :deep(.para.numbered) {
  position: relative;
}
.doc :deep(.para.numbered[data-marker]::before) {
  content: attr(data-marker);
  position: absolute;
  right: 100%;
  padding-right: var(--marker-gap); /* MARKER_GAP_EM, from `headingNumberLayout` */
  white-space: nowrap;
  user-select: none;
  pointer-events: none;
}

/* a table of contents (E9.31): its entries are drawn in their Contents styles, as links; no pages in flow */
.doc :deep(nav.toc) {
  position: relative;
  margin: 4px 0 12px;
  padding: 6px 8px 34px;
  border-radius: 6px;
  outline: 1px dashed transparent;
  user-select: none;
}
.doc :deep(nav.toc:hover),
.doc :deep(nav.toc.picked) {
  outline-color: color-mix(in srgb, var(--app) 55%, transparent);
}
.doc :deep(nav.toc.picked) {
  background: color-mix(in srgb, var(--app) 7%, transparent);
}
.doc :deep(.toc-entry) {
  display: flex;
  align-items: baseline;
  color: inherit;
  text-decoration: none;
}
.doc :deep(.toc-words) {
  min-width: 0;
}
.doc :deep(.toc-page) {
  min-width: 2em;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.doc :deep(.toc-entry:hover),
.doc :deep(.toc-entry:focus-visible) {
  text-decoration: underline;
}
.doc :deep(.toc-number) {
  display: inline-block;
  min-width: 2.2em;
  font-variant-numeric: tabular-nums;
}
.doc :deep(.toc-empty) {
  margin: 0;
  color: var(--muted);
  font-style: italic;
}
.doc :deep(.toc-chip) {
  position: absolute;
  left: 8px;
  bottom: 6px;
  font: inherit;
  font-size: 12px;
  padding: 2px 10px;
  border-radius: 999px;
  border: 1px solid var(--line-field); /* a control's edge: 3:1 (BITV 1.4.11) */
  background: var(--surface);
  color: var(--muted);
  cursor: pointer;
}
.doc :deep(.toc-chip:hover),
.doc :deep(.toc-chip:focus-visible) {
  color: var(--ink);
  border-color: var(--app);
}

/* a reference (step H): a quiet iris underline; broken, a dashed rose one with a sign (never colour alone) */
.doc :deep(.ref) {
  border-bottom: 1.5px solid var(--iris);
  cursor: pointer;
  user-select: all;
}
.doc :deep(.ref.page) {
  color: var(--muted);
}
.doc :deep(.ref.broken) {
  color: var(--danger);
  border-bottom: 1.5px dashed var(--danger);
}

/* who wrote what */
.by {
  background: color-mix(in srgb, var(--a) 13%, transparent);
  border-bottom: 2px solid var(--a);
}
.via {
  border-bottom-style: dotted;
}
.overlay {
  background: color-mix(in srgb, var(--a, var(--app)) 10%, transparent);
}

/* a gloss (E17.6, D1851): each pair of glasses its own kind of mark, so several stack; spelling's is a wavy underline,
   and its tick in the margin is the cue that is not colour */
.gloss-spelling {
  text-decoration: underline wavy var(--gloss-spelling);
  text-decoration-thickness: 1.5px;
  text-underline-offset: 3px;
  text-decoration-skip-ink: none;
}

/* what a search found (E9.28): a band and an underline, never colour alone; the one being looked at has an outline too */
.found {
  background: color-mix(in srgb, var(--purpose-input) 55%, transparent);
  border-bottom: 3px solid var(--app);
}
.found.now {
  outline: 2px solid var(--ink);
  outline-offset: 1px;
  background: color-mix(in srgb, var(--purpose-input) 80%, transparent);
}

/* colleagues in the text */
.zone {
  background: color-mix(in srgb, var(--c) 14%, transparent);
  border-bottom: 2px solid var(--c);
  border-radius: 2px;
}
/* what others do on their devices (D3134): held words as a zone; a selection's edge is dashed and waiting words' dotted,
   so that none is told by its colour alone (WCAG 1.4.1) */
.theirs-held {
  background: color-mix(in srgb, var(--c) 14%, transparent);
  border-bottom: 2px solid var(--c);
  border-radius: 2px;
}
.theirs-selected:not(.theirs-held) {
  background: color-mix(in srgb, var(--c) 14%, transparent);
  border-bottom: 1px dashed var(--c);
}
.theirs-pending {
  text-decoration: underline dotted var(--muted);
  text-decoration-thickness: 2px;
  text-underline-offset: 3px;
}
.seg[hidden] {
  display: none;
}
.peer-caret {
  position: relative;
  display: inline-block;
  width: 0;
  height: 1em;
  vertical-align: baseline;
  pointer-events: none;
  user-select: none;
}
.peer-caret i {
  position: absolute;
  left: -1px;
  top: -0.2em;
  width: 2px;
  height: 1.45em;
  background: var(--c);
  border-radius: 1px;
}
.peer-caret b {
  position: absolute;
  left: -1px;
  top: -1.6em;
  padding: 0 6px;
  font: 600 11px/18px var(--font-ui);
  color: #fff;
  background: var(--c);
  border-radius: 5px 5px 5px 0;
  white-space: nowrap;
}

/* what the ai proposes */
.proposal {
  cursor: pointer;
  background: color-mix(in srgb, var(--iris) 9%, transparent);
  border-radius: 3px;
}
.proposal:not(.remark) {
  text-decoration: line-through;
  text-decoration-color: var(--iris);
  text-decoration-thickness: 1.5px;
}
.proposal.remark {
  text-decoration: underline wavy var(--iris);
  text-underline-offset: 3px;
}
.proposal.hot,
.reply.hot {
  outline: 2px solid color-mix(in srgb, var(--iris) 55%, transparent);
}
.reply {
  margin-left: 3px;
  padding: 0 4px;
  color: #4a3aa8;
  background: color-mix(in srgb, var(--iris) 14%, transparent);
  border-radius: 4px;
  font-weight: 500;
  cursor: pointer;
  user-select: none;
}
.line-holder {
  display: inline-block;
  width: 1px; /* wider than the room beside a float as wide as the paragraph, so the line goes below it (D1783) */
  height: 1em;
  vertical-align: top; /* it does not make the line taller */
  user-select: none;
}
.after-end {
  min-height: 3em; /* room enough to aim at below the end of the text (D1782) */
  cursor: text;
}
</style>
