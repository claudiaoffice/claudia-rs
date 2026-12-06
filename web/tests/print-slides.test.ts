// Printing a presentation (D917, D918): the slide session's print setup and language, the bar's choices for slides,
// and the print sources that let one preview print a text and a presentation alike.
import { afterEach, describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'
import type { PrintSetupData } from '@claudia/layout'
import type { Welcome } from '~/lib/protocol'
import { SlideSession } from '~/lib/slide-session'
import type { TextSession } from '~/lib/text-session'
import {
  DEFAULT_PAGE,
  DEFAULT_PRINT,
  LAYOUTS,
  MARGINS,
  NO_MARGIN,
  SLIDE_PAPERS,
  TEXT_PAPERS,
  describe as describePage,
  marginPreset,
  withLayout,
  withSlidePaper,
} from '~/lib/print/setup'
import { pdfOfPages, slideDocument, slideSource, textSource, type PrintPages } from '~/lib/print/source'
import { usePrint } from '~/lib/print/use-print'
import type { PrintAssets } from '~/lib/print/assets'
import { FakeServer } from './support/fake-server'

const layoutCalls = vi.hoisted(() => ({ slides: [] as unknown[], text: [] as unknown[], pdf: [] as unknown[] }))
vi.mock('@claudia/layout', async (original) => {
  const real = await original<typeof import('@claudia/layout')>()
  const pages = (slides?: number) => ({ list: { version: 'x', pages: [{ width: 1, height: 1, items: [] }] }, geometry: {}, notes: [], embedded: new Map(), images: [], ...(slides === undefined ? {} : { slides, perPage: 1 }) })
  return {
    ...real,
    layoutSlides: (doc: unknown, ...rest: unknown[]) => (layoutCalls.slides.push([doc, ...rest]), pages(3)),
    layoutText: (doc: unknown, ...rest: unknown[]) => (layoutCalls.text.push([doc, ...rest]), pages()),
    slideFontsNeeded: () => ['slide-font'],
    fontsNeeded: () => ['text-font'],
    writePdf: (...args: unknown[]) => (layoutCalls.pdf.push(args), new Uint8Array([37])),
  }
})

const WELCOME: Welcome = {
  user: 'ann',
  role: 'owner',
  doc: 'talk',
  app: 'creates',
  branch: 'main',
  revision: 'main:0',
  id: 1,
  color: '#e6194b',
  people: [],
  presence: [],
  checkpoints: [],
  limits: { max_text: 32767 },
  branches: [{ name: 'main', head: 'main:0', active: true, forked_from: null }],
  proposal: null,
  returned: null,
}

const STYLE = { id: 'body-text', name: 'Body text', purpose: '', based_on: null, to_name: false, kind: 'paragraph', css: {}, computed: {}, resolved: { color: '#1f1a33' } }
const SVG = { id: 'v'.repeat(64), format: 'svg', width: 10, height: 10, animated: false, data: btoa('<svg/>'), first_frame: null }
const PNG = { id: 'p'.repeat(64), format: 'png', width: 10, height: 10, animated: false, data: 'iVBO', first_frame: null }
const box = (id: string, slide: string) => ({ id, kind: 'text', w: 400, h: 100, style: 'plain-box', paragraph: { style: 'body-text', text: id, runs: [] }, ref: null, imported: null, rotation: 0, snap: true, anchor: { kind: 'slide', holder: slide, x: 0, y: 0 } })
const HANDOUTS: PrintSetupData = { layout: 'handouts-6', page: { ...DEFAULT_PAGE, margins: [36000, 36000, 36000, 36000] } }

function server(link: FakeServer, extra: Record<string, (params: any) => any> = {}) {
  link.handlers = {
    slides: () => [
      { id: 's1', objects: 1 },
      { id: 's2', objects: 1 },
    ],
    slide: ({ slide }) => ({ revision: 'main:0', slide, objects: [box(`${slide}-box`, slide)] }),
    shapes: () => ({ library: [], document: [] }),
    images: () => [SVG, PNG],
    styles: () => [STYLE],
    style_model: () => ({}),
    palette: () => ({ type: 'palette', roles: [], readings: [] }),
    log: () => [],
    chat_log: () => [],
    checkpoints: () => [],
    history: () => ({ can_undo: false, can_redo: false, undo_label: '', redo_label: '' }),
    branches: () => [{ name: 'main', head: 'main:0', active: true, forked_from: null }],
    restore_policy: () => ({ policy: 'consensus' }),
    presence: () => ({}),
    ...extra,
  }
}

async function opened(extra: Record<string, (params: any) => any> = {}) {
  const link = new FakeServer('creates', { welcome: WELCOME })
  server(link, extra)
  const session = new SlideSession(() => link, { retryDelays: [1] })
  await session.open()
  return { link, session, state: session.state }
}
const PRINTING = {
  print_setup: () => DEFAULT_PRINT,
  language: () => ({ language: 'de' }),
  set_print_setup: () => ({ revision: 'main:1' }),
  set_language: () => ({ revision: 'main:1' }),
}

afterEach(() => {
  layoutCalls.slides.length = 0
  layoutCalls.text.length = 0
  layoutCalls.pdf.length = 0
})

describe('a presentation knows how it prints (D917)', () => {
  it('loads its print setup and language, and follows them', async () => {
    const { link, state, session } = await opened(PRINTING)
    expect(state.printSetup).toEqual(DEFAULT_PRINT)
    expect(state.language).toBe('de')
    link.push('print_setup', { type: 'print_setup', setup: HANDOUTS })
    expect(state.printSetup).toEqual(HANDOUTS)
    link.push('language', { type: 'language', language: null })
    expect(state.language).toBeNull()
    session.close()
  })
  it('changes them in one step each; one who only looks cannot', async () => {
    const { link, session, state } = await opened(PRINTING)
    expect(await session.setPrintSetup(HANDOUTS)).toBe(true)
    expect(link.sent('set_print_setup').at(-1)).toMatchObject({ setup: HANDOUTS, base: 'main:0' })
    expect(await session.setLanguage('fr')).toBe(true)
    expect(link.sent('set_language').at(-1)).toMatchObject({ language: 'fr' })
    state.me.role = 'viewer'
    expect(await session.setPrintSetup(DEFAULT_PRINT)).toBe(false)
    expect(await session.setLanguage(null)).toBe(false)
    expect(link.sent('set_print_setup')).toHaveLength(1)
    session.close()
  })
  it('on a server that does not print slides, knows neither', async () => {
    const { state, session } = await opened()
    expect(state.printSetup).toBeNull()
    expect(state.language).toBeUndefined()
    session.close()
  })
})

describe('the bar for slides (D917, D918)', () => {
  it('offers the slide-sized paper to presentations only, first', () => {
    expect(SLIDE_PAPERS[0]!.id).toBe('slide')
    expect(TEXT_PAPERS.some((p) => p.id === 'slide')).toBe(false)
    expect(SLIDE_PAPERS.slice(1)).toEqual(TEXT_PAPERS)
  })
  it('lists the layouts, slides first', () => {
    expect(LAYOUTS.map((l) => l.value)).toEqual(['slides', 'handouts-2', 'handouts-3', 'handouts-4', 'handouts-6', 'handouts-9'])
  })
  it('moves handouts off the slide-sized paper to A4 portrait with narrow margins', () => {
    const next = withLayout(DEFAULT_PRINT, 'handouts-3')
    const m = MARGINS[0]!.mpt
    expect(next).toEqual({ layout: 'handouts-3', page: { ...DEFAULT_PRINT.page, paper: 'a4', width: 595276, height: 841890, orientation: 'portrait', margins: [m, m, m, m] } })
    expect(withLayout(next, 'handouts-3')).toBe(next)
    // on any other paper, the page stays; slides lie landscape
    expect(withLayout(next, 'handouts-9').page).toEqual(next.page)
    expect(withLayout(next, 'slides')).toEqual({ layout: 'slides', page: { ...next.page, orientation: 'landscape' } })
  })
  it('makes the slide-sized paper the slide itself: landscape, no margins', () => {
    expect(withSlidePaper(DEFAULT_PAGE)).toEqual(DEFAULT_PRINT.page)
    expect(marginPreset(DEFAULT_PRINT.page, [NO_MARGIN, ...MARGINS])).toBe('none')
    expect(marginPreset(DEFAULT_PRINT.page)).toBeNull()
  })
  it('counts the slides in the status line', () => {
    expect(describePage(DEFAULT_PAGE, 2, 7)).toBe('7 slides on 2 pages · A4 portrait')
    expect(describePage(DEFAULT_PRINT.page, 1, 1)).toBe('1 slide on 1 page · Slide size landscape')
  })
})

function fakeAssets() {
  return {
    hyphenator: vi.fn(async (language: string | null | undefined) => (language ? ({ language } as never) : null)),
    ensure: vi.fn(async () => {}),
    fonts: { fonts: true },
    resolver: { resolver: true },
    withDocument() {
      return this // a session outside a browser draws with no fonts of its own
    },
  } as unknown as PrintAssets & { hyphenator: ReturnType<typeof vi.fn>; ensure: ReturnType<typeof vi.fn> }
}

describe('printing a presentation: its print source', () => {
  it('hands the layout library the slides in order, the styles and the pictures (an SVG one as its text)', async () => {
    const { session } = await opened(PRINTING)
    const doc = slideDocument(session)
    expect(doc.slides.map((s) => [s.id, s.objects.map((o) => o.id)])).toEqual([
      ['s1', ['s1-box']],
      ['s2', ['s2-box']],
    ])
    expect(doc.styles).toEqual([{ id: 'body-text', based_on: null, resolved: { color: '#1f1a33' } }])
    expect(doc.images).toMatchObject([
      { id: SVG.id, format: 'svg', svg: '<svg/>' },
      { id: PNG.id, format: 'png' },
    ])
    expect(doc).toMatchObject({ print: DEFAULT_PRINT, language: 'de' })
    session.close()
  })
  it('prints what the layout of a slide shows beneath it, behind the slide\'s own objects (E10.27, D1546)', async () => {
    const onLayout = (id: string) => ({ ...box(id, 'l1'), anchor: { kind: 'slide', holder: 'l1', x: 0, y: 780 } })
    const { session } = await opened({
      ...PRINTING,
      slide: ({ slide }) => ({ revision: 'main:0', slide, layout: slide === 's1' ? 'l1' : 'basic', under: slide === 's1' ? [onLayout('footer')] : [], objects: [box(`${slide}-box`, slide)] }),
    })
    expect(slideDocument(session).slides.map((s) => [s.id, s.objects.map((o) => o.id)])).toEqual([
      ['s1', ['footer', 's1-box']],
      ['s2', ['s2-box']],
    ])
    session.close()
  })
  it('hands a container to the layout as it is, with the definitions: the layout prints the picture it shows (D390, D1701)', async () => {
    const container = (id: string, definition: string) => ({ ...box(id, 's1'), kind: 'container', paragraph: null, ref: definition })
    const { session, state } = await opened({
      ...PRINTING,
      slide: ({ slide }) => ({ revision: 'main:0', slide, objects: slide === 's1' ? [container('pending', 'r2'), container('drawn', 'r1')] : [] }), // front first (D1740)
    })
    const definition = (id: string, image: string | null) => ({ format: 1, id, type: 'latex', source: 'x', params: {}, image, renderer: '' })
    state.containers = { r1: definition('r1', PNG.id), r2: definition('r2', null) } // the picture is the definition's: the object only points at it
    const [first] = slideDocument(session).slides
    expect(first!.objects.map((o) => [o.id, o.kind, o.ref])).toEqual([
      ['drawn', 'container', 'r1'],
      ['pending', 'container', 'r2'],
    ])
    expect(slideDocument(session).containers).toEqual([{ id: 'r1', image: PNG.id }, { id: 'r2', image: null }])
    session.close()
  })
  it('gives the words of a list item the marker the slide draws, so the pages draw it too (E9.21, E9.22)', async () => {
    const { session, state } = await opened(PRINTING)
    state.labels['s1-box'] = { marker: '1.', path: [1], number: '1' }
    const [first, second] = slideDocument(session).slides
    expect(first!.objects[0]!.paragraph).toMatchObject({ mark: { marker: '1.', indent: 0 } })
    expect(second!.objects[0]!.paragraph).not.toHaveProperty('mark')
    session.close()
  })
  it('gives an agenda its lines and its leader, so the pages draw what the slide does (E9.31)', async () => {
    const { session, state } = await opened(PRINTING)
    const box = state.objects['s1-box']!
    box.paragraph = { ...box.paragraph!, generated: { kind: 'toc', first: 1, last: 1, numbers: true, places: true, leader: 'dots' } }
    state.agendas['s1-box'] = [{ target: 't1', level: 1, number: '1', text: 'Why', style: 'slide-agenda', place: '2' }]
    const [first] = slideDocument(session).slides
    expect(first!.objects[0]!.paragraph).toMatchObject({ agenda: { lines: [{ words: '1 Why', place: '2' }], leader: 'dots' } })
    session.close()
  })
  it('reads and changes the print setup through the session', async () => {
    const { link, session, state } = await opened(PRINTING)
    const source = slideSource(session)
    expect(source.title()).toBe('talk')
    expect(source.back).toBe('the slides')
    expect(source.canChange()).toBe(true)
    expect(source.layout()).toBe('slides')
    expect(source.margins[0]).toBe(NO_MARGIN)
    expect(source.papers).toBe(SLIDE_PAPERS)
    source.setLayout('handouts-6')
    expect(link.sent('set_print_setup').at(-1)!.setup).toEqual(withLayout(DEFAULT_PRINT, 'handouts-6'))
    source.setPage({ ...DEFAULT_PRINT.page, page_numbers: true })
    expect(link.sent('set_print_setup').at(-1)!.setup).toEqual({ layout: 'slides', page: { ...DEFAULT_PRINT.page, page_numbers: true } })
    expect(source.withPaper!(DEFAULT_PAGE, 'slide')).toEqual(DEFAULT_PRINT.page)
    expect(source.withPaper!(DEFAULT_PAGE, 'a4')).toBeNull()
    source.setLanguage('it')
    expect(link.sent('set_language').at(-1)).toMatchObject({ language: 'it' })
    expect(source.language()).toBe('de')
    expect(source.canSetLanguage()).toBe(true)
    expect(source.images().map((i) => i.id)).toEqual([SVG.id, PNG.id])
    await source.prepare()
    state.me.role = 'viewer'
    expect(source.canChange()).toBe(false)
    expect(source.canSetLanguage()).toBe(false)
    session.close()
  })
  it('cannot change printing on a server that does not know it, and prints slide-sized meanwhile', async () => {
    const { session } = await opened()
    const source = slideSource(session)
    expect(source.canChange()).toBe(false)
    expect(source.page()).toEqual(DEFAULT_PRINT.page)
    expect(source.canSetLanguage()).toBe(false)
    session.close()
  })
  it('fetches the fonts and the patterns the slides need, then lays them out', async () => {
    const { session } = await opened(PRINTING)
    const source = slideSource(session)
    const assets = fakeAssets()
    const pages = await source.layOut(assets)
    expect(assets.ensure).toHaveBeenCalledWith(['slide-font'])
    expect(assets.hyphenator).toHaveBeenCalledWith('de')
    const [doc, fonts, resolver, options] = layoutCalls.slides[0] as unknown[]
    expect((doc as { slides: unknown[] }).slides).toHaveLength(2)
    expect([fonts, resolver]).toEqual([assets.fonts, assets.resolver])
    expect(options).toEqual({ hyphenator: { language: 'de' } })
    expect(source.status(pages, DEFAULT_PRINT.page)).toBe('3 slides on 1 page · Slide size landscape')
    pdfOfPages(assets, pages, new Map(), source)
    expect(layoutCalls.pdf[0]).toMatchObject([pages.list.pages, assets.fonts, expect.any(Function), { title: 'talk', lang: 'de', producer: 'claudia creates' }, {}])
    session.close()
  })
  it('watches everything the pages are drawn from', async () => {
    const { link, session } = await opened(PRINTING)
    const source = slideSource(session)
    const before = JSON.stringify(source.watched())
    link.push('print_setup', { type: 'print_setup', setup: HANDOUTS })
    expect(JSON.stringify(source.watched())).not.toBe(before)
    session.close()
  })
})

describe('printing a text: its print source', () => {
  function textSession(over: Partial<Record<string, unknown>> = {}) {
    const state = reactive({ revision: 'main:1', entries: [] as { revision: string; author: string }[], me: { user: 'ann', role: 'owner' }, doc: 'essay', paragraphs: [{ id: 'b1', style: 'body', text: 'Hi', runs: [] }], styles: {}, lists: [], schemes: [], page: DEFAULT_PAGE, language: null as string | null | undefined, objects: {}, shapes: {}, images: { [PNG.id]: PNG }, containers: {}, ...over })
    const session = {
      state,
      readOnly: false,
      setPage: vi.fn(),
      setLanguage: vi.fn(),
      printTables: vi.fn(async () => []),
    }
    return session as unknown as TextSession & typeof session
  }
  it('offers no layouts and no slide-sized paper, and changes the page and the language through the session', async () => {
    const session = textSession()
    const source = textSource(session)
    expect([source.layouts, source.layout(), source.papers, source.margins, source.back]).toEqual([[], null, TEXT_PAPERS, MARGINS, 'the text'])
    source.setLayout('handouts-2') // nothing to change
    source.setPage({ ...DEFAULT_PAGE, orientation: 'landscape' })
    expect(session.setPage).toHaveBeenCalledWith({ ...DEFAULT_PAGE, orientation: 'landscape' })
    source.setLanguage('de')
    expect(session.setLanguage).toHaveBeenCalledWith('de')
    expect(source.canChange()).toBe(true)
    expect(source.canSetLanguage()).toBe(true)
    expect(source.title()).toBe('essay')
  })
  it('fetches the tables once, and lays the text out with the objects and pictures the session holds (D1701)', async () => {
    const session = textSession({ language: 'en-GB' })
    const source = textSource(session)
    expect(source.images()).toEqual([PNG])
    await source.prepare()
    expect(session.printTables).toHaveBeenCalledTimes(1)
    const assets = fakeAssets()
    const pages = await source.layOut(assets)
    expect(assets.ensure).toHaveBeenCalledWith(['text-font'])
    expect(assets.hyphenator).toHaveBeenCalledWith('en-GB')
    expect(source.status(pages, DEFAULT_PAGE)).toBe('1 page · A4 portrait')
    pdfOfPages(assets, pages, new Map(), source)
    expect(layoutCalls.pdf[0]).toMatchObject([pages.list.pages, assets.fonts, expect.any(Function), { title: 'essay', lang: 'en-GB', producer: 'claudia composes' }, {}])
    // a text's headings become the PDF's bookmarks (E9.31)
    const outline = [{ title: 'Why', level: 1, page: 0, top: 0 }]
    pdfOfPages(assets, { ...pages, outline }, new Map(), source)
    expect(layoutCalls.pdf[1]![4]).toEqual({ outline })
  })
  it('prints the text without its tables when a server has none to give', async () => {
    const session = textSession({ page: null, language: undefined, doc: '', images: {} })
    session.printTables.mockRejectedValue(new Error('old server'))
    const source = textSource(session)
    await source.prepare()
    expect(source.images()).toEqual([])
    expect(source.canChange()).toBe(false)
    expect(source.canSetLanguage()).toBe(false)
    expect(source.page()).toBe(DEFAULT_PAGE)
    expect(source.title()).toBe('document')
    const pages: PrintPages = { list: { version: 'x', pages: [] }, geometry: {} as never, notes: [], embedded: new Map([['e', new Uint8Array([1])]]) }
    pdfOfPages(fakeAssets(), pages, new Map(), source)
    const [, , image, options] = layoutCalls.pdf[0] as [unknown, unknown, (id: string) => unknown, object]
    expect(image('e')).toEqual(new Uint8Array([1]))
    expect(options).not.toHaveProperty('lang')
  })
})

describe('what every window that prints has (D906, D918)', () => {
  it('opens the preview, prints from it once open, and goes back', () => {
    vi.useFakeTimers()
    const focus = vi.fn()
    const session = { openPrintPreview: vi.fn(), closePrintPreview: vi.fn() }
    const p = usePrint(session, focus)
    p.open()
    expect(p.printing.value).toBe(true)
    expect(session.openPrintPreview).toHaveBeenCalledOnce()
    const print = vi.fn(async () => {})
    p.preview.value = { print }
    p.open()
    expect(print).toHaveBeenCalledOnce()
    p.close()
    expect(p.printing.value).toBe(false)
    expect(session.closePrintPreview).toHaveBeenCalledOnce()
    vi.runAllTimers()
    expect(focus).toHaveBeenCalledOnce()
    usePrint(session).close() // nothing to focus
    vi.useRealTimers()
  })
})

// While A's preview is open it shows the document as it was when she opened it (UX-103, D1761): another person's change
// does not reach her pages, what she prints is what she sees, and her own page setup still lays them out again.
describe('the pages of a preview, frozen when it opens (UX-103, D1761)', () => {
  const step = (revision: string, author: string) => ({ revision, author })

  it('[must not break: UX-103] a text: lays out the words as they were, and says the document moved', async () => {
    // The key risk of UX-103: Ben's change slips into Ann's open preview, or into what she prints from it.
    const session = {
      state: reactive({ revision: 'main:1', entries: [step('main:1', 'ann')], me: { user: 'ann', role: 'owner' }, doc: 'essay', paragraphs: [{ id: 'b1', style: 'body', text: 'First', runs: [] }], styles: {}, lists: [], schemes: [], page: DEFAULT_PAGE, language: null, objects: {}, shapes: {}, images: {} as Record<string, typeof PNG>, containers: {} }),
      readOnly: false,
      setPage: vi.fn(),
      setLanguage: vi.fn(),
      printTables: vi.fn(async () => []),
    } as unknown as TextSession
    const source = textSource(session)
    source.freeze()
    session.state.paragraphs.push({ id: 'b2', style: 'body', text: 'Second', runs: [] } as never)
    session.state.images = { [PNG.id]: PNG } as never // the objects' pictures are read from the session (D1701): frozen with the words
    session.state.revision = 'main:2'
    session.state.entries.push(step('main:2', 'ben') as never)
    expect(source.moved()).toBe(true)
    expect(source.images()).toEqual([])
    layoutCalls.text.length = 0
    await source.layOut(fakeAssets())
    const [doc] = layoutCalls.text[0] as [unknown]
    expect(JSON.stringify(doc)).toContain('First')
    expect(JSON.stringify(doc)).not.toContain('Second')
  })

  it('a text: her own page setup lays the frozen words out again, and is not a move of the document', async () => {
    const state = reactive({ revision: 'main:1', entries: [step('main:1', 'ann')], me: { user: 'ann', role: 'owner' }, doc: 'essay', paragraphs: [{ id: 'b1', style: 'body', text: 'First', runs: [] }], styles: {}, lists: [], schemes: [], page: DEFAULT_PAGE, language: null as string | null, objects: {}, shapes: {}, images: {}, containers: {} })
    const session = { state, readOnly: false, setPage: vi.fn(), setLanguage: vi.fn(), printTables: vi.fn(async () => []) } as unknown as TextSession & { setPage: ReturnType<typeof vi.fn> }
    const source = textSource(session)
    source.freeze()
    const before = JSON.stringify(source.watched())
    const landscape = { ...DEFAULT_PAGE, orientation: 'landscape' as const }
    source.setPage(landscape)
    expect(session.setPage).toHaveBeenCalledWith(landscape)
    expect(source.page()).toEqual(landscape)
    expect(JSON.stringify(source.watched())).not.toBe(before)
    state.revision = 'main:2'
    state.entries.push(step('main:2', 'ann'))
    expect(source.moved()).toBe(false)
    // Ben's paper, his step: her preview keeps hers, and says the document moved
    state.page = { ...DEFAULT_PAGE, paper: 'letter' } as never
    state.revision = 'main:3'
    state.entries.push(step('main:3', 'ben'))
    expect(source.page()).toEqual(landscape)
    expect(source.moved()).toBe(true)
  })

  it('a text: once thawed (the preview closed), reads the document as it is again and has nothing to say', async () => {
    const state = reactive({ revision: 'main:1', entries: [step('main:1', 'ann')], me: { user: 'ann', role: 'owner' }, doc: 'essay', paragraphs: [], styles: {}, lists: [], schemes: [], page: DEFAULT_PAGE, language: null as string | null, objects: {}, shapes: {}, images: {}, containers: {} })
    const source = textSource({ state, readOnly: false, setPage: vi.fn(), setLanguage: vi.fn() } as unknown as TextSession)
    source.freeze()
    state.page = { ...DEFAULT_PAGE, paper: 'letter' } as never
    state.revision = 'main:2'
    state.entries.push(step('main:2', 'ben'))
    source.thaw()
    expect(source.page()).toMatchObject({ paper: 'letter' })
    expect(source.moved()).toBe(false)
  })

  it('a text: a viewer, who is told no steps, is told the document moved as soon as its revision does', async () => {
    const state = reactive({ revision: 'main:1', entries: [], me: { user: 'vic', role: 'viewer' }, doc: 'essay', paragraphs: [], styles: {}, lists: [], schemes: [], page: DEFAULT_PAGE, language: null, objects: {}, shapes: {}, images: {} as Record<string, typeof PNG>, containers: {} })
    const source = textSource({ state, readOnly: true } as unknown as TextSession)
    source.freeze()
    expect(source.moved()).toBe(false)
    state.revision = 'main:2'
    expect(source.moved()).toBe(true)
  })

  it('a presentation: lays out the slides as they were, with her own layout', async () => {
    const { session, state } = await opened(PRINTING)
    const source = slideSource(session)
    source.freeze()
    const slides = state.slides.length
    state.slides.splice(0, state.slides.length)
    state.revision = 'main:7'
    state.entries.push(step('main:7', 'ben') as never)
    source.setLayout('handouts-2')
    expect(source.layout()).toBe('handouts-2')
    layoutCalls.slides.length = 0
    await source.layOut(fakeAssets())
    const [doc] = layoutCalls.slides[0] as [import('@claudia/layout').SlideDocument]
    expect(doc.slides.length).toBe(slides)
    expect(doc.print.layout).toBe('handouts-2')
    expect(source.moved()).toBe(true)
    session.close()
  })
})
