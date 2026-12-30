// What the print preview prints (D906, D918): one interface for every app that prints, so the preview — its bar, its
// zoom, Print… and Download PDF — is one component and looks and behaves the same in composes and creates. A source
// says what the document offers (papers, margins, layouts, a language), reads and changes its print setup as the
// session holds it, and lays the document out with the layout library's adapter for its app.
import { ref, shallowRef } from 'vue'
import {
  fontsNeeded,
  layoutSheet,
  layoutSlides,
  layoutText,
  PAPER_SIZES,
  sheetFontsNeeded,
  slideFontsNeeded,
  writePdf,
  type DisplayList,
  type Note,
  type OutlineEntry,
  type PageGeometry,
  type PageSetupData,
  type PaperSize,
  type PrintSetupData,
  type SheetDocument,
  type SlideDocument,
  type SlideLayout,
  type SlideObject as LayoutSlideObject,
} from '@claudia/layout'
import { ownPrintAssets, serverPrintAssets, type PrintAssets } from './assets'
import { copyOf, markOf, movedSince, type Mark } from './frozen'
import { printedContainers, printedImages, textDocument, type PrintedText } from './document'
import { DEFAULT_PAGE, DEFAULT_PRINT, describe, LAYOUTS, MARGINS, mm, NO_MARGIN, SLIDE_PAPERS, TEXT_PAPERS, withLayout, withSlidePaper, type MarginChoice } from './setup'
import type { TableInfo } from '../tables'
import type { ComposesWindowSession } from '../window-session'
import type { SlideObject, SlideSession } from '../slide-session'
import type { Session } from '../session'
import { plotlyPictures } from './chart-picture'
import { chartSizes, loadForPrint, setupOf, sheetDocument, type ChartPictures, type SheetRequest } from './sheet-document'
import { entryWords, type ContentsEntry } from '../contents'
import { readAs, type Shown } from '../references'
import { CONTENTS, DEFAULT_SHEET_PRINT_DATA, describeSheets, layoutPrint, SCALES, scaleId, withScale, type Contents, type PrintedTabs, type SheetPrintData } from './sheet'

import { translate as t } from '../i18n'
import { NO_LANGUAGE } from '../language-data'
/** A picture the document holds, as the server sends it: `data` is base64. */
export interface PrintImage {
  id: string
  format: string
  data: string
}

/** Pages ready to show and to write as a PDF, whichever app laid them out. */
export interface PrintPages {
  list: DisplayList
  geometry: PageGeometry
  notes: Note[]
  /** the bytes of pictures that SVG pictures carry inside them */
  embedded: Map<string, Uint8Array>
  /** a presentation's slide count, for the status line */
  slides?: number
  /** a workbook's sheets and chart tabs, and its slides, that were printed, for the status line */
  printed?: PrintedTabs
  /** a text's headings, the PDF's bookmarks, and the page each of its paragraphs starts on (E9.31) */
  outline?: OutlineEntry[]
  pageOf?: ReadonlyMap<string, number>
}

/** A choice the bar of the preview offers on top of the page: a list of options and the one that is chosen. */
export interface PrintChoice {
  readonly options: readonly { value: string; label: string }[]
  value(): string
  set(value: string): void
  /** whether the choice can be made at the moment (a selection needs cells selected, a chart tab has no scale) */
  enabled?(value: string): boolean
}

export interface PrintSource {
  /** what goes back from the preview: "the text", "the slides" */
  readonly back: string
  /** the document's name, for the PDF's title and file name */
  title(): string
  /** whether this person may change how the document prints (a viewer may not; an old server cannot) */
  canChange(): boolean
  page(): PageSetupData
  setPage(page: PageSetupData): void
  readonly papers: readonly PaperSize[]
  readonly margins: readonly MarginChoice[]
  /** the layouts offered, or none where the document has only one way to print */
  readonly layouts: readonly { value: SlideLayout; label: string }[]
  layout(): SlideLayout | null
  setLayout(layout: SlideLayout): void
  /** what a sheet prints: the sheet, the selection or the whole workbook (computes) */
  readonly contents?: PrintChoice
  /** how big the cells are drawn (computes) */
  readonly scale?: PrintChoice
  /** which way the page lies, where that is not a thing of the whole document: a workbook's sheets lie each their way
   * (D1004), so the bar's Portrait and Landscape change the sheet that is shown */
  readonly orientation?: { value(): 'portrait' | 'landscape'; set(orientation: 'portrait' | 'landscape'): void }
  /** a paper chosen from the list: some papers bring an orientation and margins with them */
  withPaper?(page: PageSetupData, id: string): PageSetupData | null
  /** the language, `null` when not set; `undefined` when the server does not know languages */
  language(): string | null | undefined
  canSetLanguage(): boolean
  setLanguage(tag: string | null): void
  /** what the pages depend on: the preview lays out again when it changes */
  watched(): unknown
  /** fetch what the session does not keep (composes' objects); once, before the first layout */
  prepare(): Promise<void>
  /** the pictures the document holds */
  images(): readonly PrintImage[]
  /** the fonts this document is laid out with: claudia's own on a device, those of its server otherwise */
  assets(): Promise<PrintAssets>
  layOut(assets: PrintAssets): Promise<PrintPages>
  /** the status line under the pages */
  status(pages: PrintPages, page: PageSetupData): string
  /** the PDF's producer */
  readonly producer: string
  /** tell the server that this window printed, or saved a PDF of, `pages` pages: it records it (D1271) */
  report(kind: 'print' | 'pdf', pages: number): void
  /** the preview opens: from now on the pages are laid out from the document as it is now, and only this person's own
   *  page setup and language change them (UX-103, D1761) */
  freeze(): void
  /** someone else changed the document since it was frozen: the preview says so */
  moved(): boolean
  /** the preview closed: the copy is let go, and the source reads the document as it is again */
  thaw(): void
}

/** The PDF of laid-out pages. No date is written into it, so the same document gives the same file everywhere. */
export function pdfOfPages(assets: PrintAssets, pages: PrintPages, images: Map<string, Uint8Array>, source: PrintSource): Uint8Array {
  const lang = source.language()
  const info = { title: source.title(), ...(lang ? { lang } : {}), producer: source.producer }
  return writePdf(pages.list.pages, assets.fonts, (id) => images.get(id) ?? pages.embedded.get(id), info, pages.outline?.length ? { outline: pages.outline } : {})
}

/** The notes worth telling: none about hyphenation where words are never hyphenated. */
const toldNotes = (notes: Note[], assets: PrintAssets): Note[] => (assets.hyphenates ? notes : notes.filter((note) => note.kind !== 'hyphenation'))

/** No layout choice: the `layouts`/`layout`/`setLayout` of a document that prints one way. */
const ONE_WAY = { layouts: [] as const, layout: () => null, setLayout: () => {} }

// ------------------------------------------------------------------------------ composes
/** A text (composes): its paragraphs flow over the pages, with the objects the session holds (D1701); the tables, with
 * their totals, are fetched once for the preview. */
export function textSource(session: ComposesWindowSession): PrintSource {
  const state = session.state
  let tables: TableInfo[] = []
  const live = (): PrintedText => ({
    paragraphs: state.paragraphs,
    styles: state.styles,
    page: state.page,
    language: state.language,
    lists: state.lists,
    schemes: state.schemes,
    objects: state.objects,
    shapes: state.shapes,
    images: state.images,
    containers: state.containers,
  })
  /** Once frozen (D1761): everything the pages are laid out from, with her own page and language. */
  const frozen = shallowRef<{ mark: Mark; content: PrintedText; page: PageSetupData; language: string | null | undefined } | null>(null)
  const page = () => frozen.value?.page ?? state.page ?? DEFAULT_PAGE
  const language = () => (frozen.value ? frozen.value.language : state.language)
  return {
    back: t('the text'),
    title: () => state.doc || 'document',
    canChange: () => !session.readOnly && state.page !== null,
    page,
    setPage: (next) => {
      if (frozen.value) frozen.value = { ...frozen.value, page: next }
      void session.setPage(next)
    },
    papers: TEXT_PAPERS,
    margins: MARGINS,
    ...ONE_WAY,
    language,
    canSetLanguage: () => !session.readOnly && state.language !== undefined,
    setLanguage: (tag) => {
      if (frozen.value) frozen.value = { ...frozen.value, language: tag }
      void session.setLanguage(tag)
    },
    watched: () =>
      frozen.value ? [frozen.value.page, frozen.value.language, state.fontsDrawn] : [state.paragraphs, state.styles, state.page, state.language, state.fontsDrawn],
    freeze: () => void (frozen.value = { mark: markOf(state), content: copyOf(live()), page: copyOf(page()), language: state.language }),
    moved: () => !!frozen.value && movedSince(state, frozen.value.mark),
    thaw: () => void (frozen.value = null),
    async prepare() {
      try {
        tables = await session.printTables()
      } catch {
        tables = [] // the tables are not printed; the rest is
      }
    },
    images: () => Object.values(frozen.value?.content.images ?? state.images),
    // a window that gets no fonts from a server is one of a device
    assets: () => (session.fonts ? serverPrintAssets() : ownPrintAssets()),
    async layOut(shared) {
      const assets = shared.withDocument(session.fonts?.shown() ?? []) // the files the editors draw with (E3.13 h)
      const doc = textDocument({ ...(frozen.value?.content ?? live()), page: page(), language: language() }, tables)
      // the patterns of the text's language, and of each language a paragraph states (E17.7, D1858)
      const stated = [...new Set(doc.paragraphs.map((p) => p.language).filter((l): l is string => !!l && l !== NO_LANGUAGE))]
      const [hyphenator, found] = await Promise.all([
        assets.hyphenator(doc.language),
        Promise.all(stated.map(async (l) => [l, await assets.hyphenator(l)] as const)),
        assets.ensure(fontsNeeded(doc, assets.resolver)),
      ])
      const pages = layoutText(doc, assets.fonts, assets.resolver, { hyphenator, hyphenators: new Map(found) })
      return { ...pages, notes: toldNotes(pages.notes, assets) }
    },
    status: (pages, page) => describe(page, pages.list.pages.length),
    producer: 'claudia composes',
    report: (kind, pages) => void session.reportOutput(kind, pages),
  }
}

// ------------------------------------------------------------------------------ creates
/** The objects of a slide as the layout library knows them: as the server sent them (it reads what each points at,
 * D1701). The words of a list item or a numbered title carry their marker, and an agenda its lines (E9.31), so the
 * pages draw what the slide does (E9.21, E9.22). */
function printable(
  objects: readonly SlideObject[],
  markOf: (id: string) => { marker: string; indent: number } | null,
  agendaOf: (id: string) => ContentsEntry[] | null,
  shownOf: (id: string) => Shown[] | undefined,
): LayoutSlideObject[] {
  return objects.map((o) => {
    if (!o.paragraph) return o
    const mark = markOf(o.id)
    const entries = o.paragraph.generated ? agendaOf(o.id) : null
    const agenda = entries ? { lines: entries.map((e) => ({ words: entryWords(e), place: e.place })), leader: o.paragraph.generated!.leader } : null
    const text = o.paragraph.fields?.length ? readAs(o.paragraph.text, shownOf(o.id)) : o.paragraph.text // a reference: what it reads as
    return { ...o, paragraph: { ...o.paragraph, text, ...(mark ? { mark } : {}), ...(agenda ? { agenda } : {}) } }
  })
}

/** A presentation as the layout library reads it: the slides in order with their objects, beneath them what their
 * layouts show (D1546), and how it prints. */
export function slideDocument(session: SlideSession): SlideDocument {
  const state = session.state
  return {
    slides: state.slides.map((s) => ({ id: s.id, objects: printable(session.paintedObjects(s.id), (id) => session.markOf(id), (id) => session.agendaOf(id), (id) => state.referenced[id]) })),
    styles: Object.values(state.styles).map((s) => ({ id: s.id, based_on: s.based_on, resolved: s.resolved })),
    shapes: Object.values(state.shapes),
    images: printedImages(Object.values(state.images)),
    containers: printedContainers(state.containers),
    print: state.printSetup ?? DEFAULT_PRINT,
    language: state.language ?? null,
  }
}

/** A presentation (creates): slides one to a page or as handouts (D917); everything it needs is in the session. */
export function slideSource(session: SlideSession): PrintSource {
  const state = session.state
  const frozen = shallowRef<{ mark: Mark; doc: SlideDocument; images: PrintImage[]; print: PrintSetupData; language: string | null | undefined } | null>(null)
  const setup = () => frozen.value?.print ?? state.printSetup ?? DEFAULT_PRINT
  const canChange = () => !session.readOnly && state.printSetup !== null
  const changeSetup = (next: PrintSetupData) => {
    if (frozen.value) frozen.value = { ...frozen.value, print: next }
    void session.setPrintSetup(next)
  }
  return {
    back: t('the slides'),
    title: () => state.doc || 'presentation',
    canChange,
    page: () => setup().page,
    setPage: (page) => changeSetup({ ...setup(), page }),
    papers: SLIDE_PAPERS,
    margins: [NO_MARGIN, ...MARGINS],
    layouts: LAYOUTS,
    layout: () => setup().layout,
    setLayout: (layout) => changeSetup(withLayout(setup(), layout)),
    withPaper: (page, id) => (id === 'slide' ? withSlidePaper(page) : null),
    language: () => (frozen.value ? frozen.value.language : state.language),
    canSetLanguage: () => !session.readOnly && state.language !== undefined,
    setLanguage: (tag) => {
      if (frozen.value) frozen.value = { ...frozen.value, language: tag }
      void session.setLanguage(tag)
    },
    watched: () => (frozen.value ? [frozen.value.print, frozen.value.language, state.fontsDrawn] : [state.slides, state.objects, state.order, state.styles, state.shapes, state.images, state.printSetup, state.language, state.labels, state.agendas, state.referenced, state.fontsDrawn]),
    freeze: () =>
      void (frozen.value = { mark: markOf(state), doc: copyOf(slideDocument(session)), images: copyOf(Object.values(state.images)), print: copyOf(setup()), language: state.language }),
    moved: () => !!frozen.value && movedSince(state, frozen.value.mark),
    thaw: () => void (frozen.value = null),
    prepare: async () => {},
    images: () => frozen.value?.images ?? Object.values(state.images),
    assets: serverPrintAssets,
    async layOut(shared) {
      const assets = shared.withDocument(session.fonts?.shown() ?? []) // the files the editors draw with (E3.13 h)
      const doc = frozen.value ? { ...frozen.value.doc, print: frozen.value.print, language: frozen.value.language ?? null } : slideDocument(session)
      const [hyphenator] = await Promise.all([assets.hyphenator(doc.language ?? null), assets.ensure(slideFontsNeeded(doc, assets.resolver))])
      return layoutSlides(doc, assets.fonts, assets.resolver, { hyphenator })
    },
    status: (pages, page) => describe(page, pages.list.pages.length, pages.slides),
    producer: 'claudia creates',
    report: (kind, pages) => void session.reportOutput(kind, pages),
  }
}

// ------------------------------------------------------------------------------ computes
/** What a workbook's print needs of its window: which sheet or slide is shown and which cells are selected. */
export interface SheetWindow {
  shown(): { kind: 'sheet' | 'slide'; id: string }
  /** first row, first column, last row, last column of the selection on the shown sheet, or `null` */
  selection(): [number, number, number, number] | null
  /** the SVG pictures of charts; Plotly's unless a test gives its own */
  charts?: ChartPictures
}

/** A workbook (computes): its sheets, each one the way it is set up, on the workbook's page (E6.19, D1001–D1009). */
export function sheetSource(session: Session, window: SheetWindow): PrintSource {
  const state = session.state
  const contents = ref<Contents>('sheet')
  const pictures = window.charts ?? plotlyPictures(session)
  const made = new Map<string, string | null>() // the pictures of charts for one revision of the document
  let madeAt: string | null = null
  const request = (): SheetRequest => ({ contents: contents.value, shown: window.shown(), selection: window.selection() })
  /** Once frozen (D1761): her page, language and sheets' setups, and the workbook as laid out for each request. */
  const frozen = shallowRef<{ mark: Mark; page: PageSetupData; language: string | null | undefined; sheetPrint: Record<string, SheetPrintData>; docs: Map<string, SheetDocument> } | null>(null)
  const setupOfSheet = (id: string) => (frozen.value ? (frozen.value.sheetPrint[id] ?? DEFAULT_SHEET_PRINT_DATA) : setupOf(session, id))
  const setup = () => setupOfSheet(window.shown().id)
  const page = () => frozen.value?.page ?? state.printPage ?? DEFAULT_PAGE
  const language = () => (frozen.value ? frozen.value.language : state.language)
  const changeSheet = (id: string, next: SheetPrintData) => {
    if (frozen.value) frozen.value = { ...frozen.value, sheetPrint: { ...frozen.value.sheetPrint, [id]: next } }
    void session.setSheetPrint(id, next)
  }
  /** The workbook as the layout library reads it, from the session as it is now, with the pictures of its charts. */
  async function workbook(asked: SheetRequest): Promise<SheetDocument> {
    await loadForPrint(session, asked)
    if (madeAt !== state.revision) {
      made.clear()
      madeAt = state.revision
    }
    const sizes = chartSizes(session, asked)
    await Promise.all([...sizes].filter(([spec]) => !made.has(spec)).map(async ([spec, [w, h]]) => void made.set(spec, await pictures(spec, w, h))))
    const drawn = new Map<string, string>()
    for (const spec of sizes.keys()) {
      const svg = made.get(spec)
      if (svg) drawn.set(spec, svg)
    }
    return sheetDocument(session, asked, drawn)
  }
  /** The frozen workbook of this request (laid out from the session the first time it is asked for), with her setup. */
  async function frozenWorkbook(asked: SheetRequest, now: NonNullable<typeof frozen.value>): Promise<SheetDocument> {
    const key = JSON.stringify(asked)
    let kept = now.docs.get(key)
    if (!kept) now.docs.set(key, (kept = copyOf(await workbook(asked))))
    const sheets = kept.sheets.map((sheet) => (sheet.kind === 'slide' ? sheet : { ...sheet, print: layoutPrint(setupOfSheet(sheet.id)) }))
    return { ...kept, sheets, page: page(), language: language() ?? null }
  }
  const canChange = () => !session.readOnly && state.printPage !== null
  const selected = () => {
    const [r0, c0, r1, c1] = window.selection() ?? [0, 0, 0, 0]
    return window.shown().kind === 'sheet' && (r0 !== r1 || c0 !== c1)
  }
  return {
    back: t('the sheets'),
    title: () => state.doc || 'workbook',
    canChange,
    page,
    setPage: (next) => {
      if (frozen.value) frozen.value = { ...frozen.value, page: next }
      void session.setPrintPage(next)
    },
    papers: TEXT_PAPERS,
    margins: MARGINS,
    ...ONE_WAY,
    contents: {
      // with a slide shown it is "This slide", and there are no cells to select (UX-73)
      get options() {
        return window.shown().kind === 'slide' ? CONTENTS.filter((c) => c.value !== 'selection').map((c) => (c.value === 'sheet' ? { value: c.value, label: t('This slide') } : c)) : CONTENTS
      },
      value: () => contents.value,
      set: (value) => void (contents.value = value as Contents),
      enabled: (value) => value !== 'selection' || selected(),
    },
    scale: {
      options: SCALES.map((s) => ({ value: s.id, label: s.label })),
      value: () => scaleId(setup().scale),
      set: (id) => changeSheet(window.shown().id, withScale(setup(), id)),
      enabled: () => window.shown().kind === 'sheet' || contents.value === 'workbook',
    },
    orientation: {
      // a slide lies the way its 16:9 frame does (D1473): it has no setup of its own to change
      value: () => (window.shown().kind === 'slide' ? 'landscape' : setup().orientation),
      set: (orientation) => void (window.shown().kind !== 'slide' && changeSheet(window.shown().id, { ...setup(), orientation })),
    },
    language,
    canSetLanguage: () => !session.readOnly && state.language !== undefined,
    setLanguage: (tag) => {
      if (frozen.value) frozen.value = { ...frozen.value, language: tag }
      void session.setLanguage(tag)
    },
    // The cells themselves are not watched (a map of every cell would be walked on every look): any step of the history
    // moves the revision, and a preview that is open lays out again.
    watched: () =>
      frozen.value
        ? [contents.value, window.shown(), window.selection(), frozen.value.page, frozen.value.language, frozen.value.sheetPrint, state.fontsDrawn]
        : [contents.value, window.shown(), window.selection(), state.revision, state.generation, state.sheets, state.tabs, state.sheetPrint, state.printPage, state.language, state.styles, state.cellStyles, state.numberFormats, state.names, state.order, state.objects, state.images, state.rowHeights, state.colWidths, state.fontsDrawn],
    freeze: () => void (frozen.value = { mark: markOf(state), page: copyOf(page()), language: state.language, sheetPrint: copyOf(state.sheetPrint), docs: new Map() }),
    moved: () => !!frozen.value && movedSince(state, frozen.value.mark),
    thaw: () => void (frozen.value = null),
    prepare: async () => {},
    images: () => Object.values(state.images),
    assets: serverPrintAssets,
    async layOut(shared) {
      const assets = shared.withDocument(session.fonts?.shown() ?? []) // the files the editors draw with (E3.13 h)
      const asked = request()
      const doc = frozen.value ? await frozenWorkbook(asked, frozen.value) : await workbook(asked)
      await assets.ensure(sheetFontsNeeded(doc, assets.resolver))
      const out = layoutSheet(doc, assets.fonts, assets.resolver)
      const first = doc.sheets[0]
      return {
        list: out.list,
        geometry: out.geometry,
        notes: out.notes,
        embedded: out.embedded,
        printed: {
          sheets: doc.sheets.filter((s) => s.kind !== 'slide').length,
          slides: doc.sheets.filter((s) => s.kind === 'slide').length,
          name: first?.name ?? '',
          orientation: doc.sheets.length === 1 && first ? (first.kind === 'sheet' ? first.print.orientation : 'landscape') : null,
        },
      }
    },
    status: (pages, page) => (pages.printed ? describeSheets(pages.list.pages.length, pages.printed, PAPER_SIZES.find((p) => p.id === page.paper)?.name ?? `${mm(page.width)} × ${mm(page.height)} mm`) : describe(page, pages.list.pages.length)),
    producer: 'claudia computes',
    report: (kind, pages) => void session.reportOutput(kind, pages),
  }
}
