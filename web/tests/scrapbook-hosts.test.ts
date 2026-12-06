// What the scrapbook needs of each app (E16.7, D1108, D2102): pinning, a place's label, a lost place, Go, sharing a copy
// (D1923); and the store of a person's scrapbook while her document is open.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { BaseSession } from '~/lib/base-session'
import { naturalSizeOf, type ScrapbookView } from '~/lib/scrapbook'
import { composesScrapbookHost } from '~/lib/scrapbook-composes'
import { sheetsScrapbookHost } from '~/lib/scrapbook-sheets'
import { slidesScrapbookHost } from '~/lib/scrapbook-slides'
import { scrapbookOf } from '~/lib/scrapbook-store'
import type { Session } from '~/lib/session'
import type { SlideSession } from '~/lib/slide-session'
import type { TextSession } from '~/lib/text-session'

/** A picture the fake `Image` below reads as 40 × 20. */
const PNG = 'iVBORw0KGgo'

class FakeImage {
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  naturalWidth = 0
  naturalHeight = 0
  set src(url: string) {
    if (url.includes(PNG)) {
      this.naturalWidth = 40
      this.naturalHeight = 20
      queueMicrotask(() => this.onload?.())
    } else queueMicrotask(() => this.onerror?.())
  }
}
beforeEach(() => vi.stubGlobal('Image', FakeImage))
afterEach(() => vi.unstubAllGlobals())

const book: ScrapbookView = { notes: [], folders: [] }

describe('the store of a scrapbook', () => {
  it('reads it once and keeps the answer of every change', async () => {
    const changed: ScrapbookView = { notes: [], folders: [{ id: 'f1', name: 'Interviews' }] }
    const session = { scrapbook: vi.fn(async () => book), changeScrapbook: vi.fn(async () => changed) } as unknown as BaseSession
    const store = scrapbookOf(session)
    expect(scrapbookOf(session)).toBe(store)
    await store.load()
    expect(store.state.loaded).toBe(true)
    expect(await store.change('scrapbook_make_folder', { name: 'Interviews' })).toBe(true)
    expect(store.state.book.folders).toEqual(changed.folders)
  })

  it('keeps what it had when the server says no', async () => {
    const session = { scrapbook: vi.fn(async () => false), changeScrapbook: vi.fn(async () => false) } as unknown as BaseSession
    const store = scrapbookOf(session)
    await store.load()
    expect(store.state.loaded).toBe(false)
    expect(await store.change('scrapbook_jot', { text: 'x' })).toBe(false)
  })

  it('asks the panel to show the notes pinned to a place, and all of them again', () => {
    const store = scrapbookOf({} as BaseSession)
    store.showPinned('p1')
    expect(store.state.pinnedTo).toBe('p1')
    store.showPinned(null)
    expect(store.state.pinnedTo).toBeNull()
  })
})

describe('the size of a picture', () => {
  it('is read from its address, and is none for one that cannot be read', async () => {
    expect(await naturalSizeOf(`data:image/png;base64,${PNG}`)).toEqual({ width: 40, height: 20 })
    expect(await naturalSizeOf('data:image/png;base64,broken')).toBeNull()
  })
})

// ------------------------------------------------------------------------------------------------------ composes
function textSession(over: Record<string, unknown> = {}) {
  const calls: string[] = []
  const session = {
    readOnly: false,
    state: {
      paragraphs: [
        { id: 'p1', text: 'Heating demand fell by 11 % in the first winter.' },
        { id: 'p2', text: 'The comparison is not yet weather-corrected.' },
      ],
      selection: { anchor: { paragraph: 'p1', offset: 15 }, focus: { paragraph: 'p1', offset: 27 } },
    },
    range: () => [{ paragraph: 'p1', offset: 15 }, { paragraph: 'p1', offset: 27 }],
    isCollapsed: () => false,
    nameOf: () => undefined,
    setSelection: vi.fn(),
    notice: vi.fn(),
    paste: (text: string) => calls.push(`paste ${text}`),
    flush: async () => {},
    ...over,
  }
  return { session: session as unknown as TextSession, calls }
}

const editor = () => ({ syncCaret: vi.fn(), scrollToParagraph: vi.fn(), focus: vi.fn(), insertPicture: vi.fn(async () => 'img1') })

describe('the scrapbook in composes', () => {
  it('pins to the words selected in the first paragraph, and to nothing for a caret', () => {
    const { session } = textSession()
    const host = composesScrapbookHost(session, editor())
    expect(host.selection()).toEqual({ element: 'p1', quote: 'fell by 11 %' })
    const caret = composesScrapbookHost(textSession({ isCollapsed: () => true }).session, editor())
    expect(caret.selection()).toBeNull()
  })

  it('says where a pin is, and whether its words are still there', () => {
    const host = composesScrapbookHost(textSession().session, editor())
    expect(host.label({ element: 'p2', quote: null })).toBe('Paragraph 2')
    expect(host.label({ element: 'p1', quote: 'fell by 11 %' })).toBe('Paragraph 1 · “fell by 11 %”')
    expect(host.alive({ element: 'p1', quote: 'fell by 11 %' })).toBe(true)
    expect(host.alive({ element: 'p1', quote: 'a mild season' })).toBe(false)
    expect(host.alive({ element: 'gone', quote: null })).toBe(false)
  })

  it('goes to a pin: its words selected and in sight', () => {
    const { session } = textSession()
    const ed = editor()
    composesScrapbookHost(session, ed).goTo({ element: 'p1', quote: 'fell by 11 %' })
    expect(session.setSelection).toHaveBeenCalledWith({ paragraph: 'p1', offset: 15 }, { paragraph: 'p1', offset: 27 })
    expect(ed.scrollToParagraph).toHaveBeenCalledWith('p1')
  })

  it('shares the text after the selection, then the picture', async () => {
    const { session, calls } = textSession()
    const ed = editor()
    expect(await composesScrapbookHost(session, ed).share({ text: 'Degree days', picture: PNG })).toBe(true)
    expect(session.setSelection).toHaveBeenCalledWith({ paragraph: 'p1', offset: 27 })
    expect(calls).toEqual(['paste Degree days'])
    expect(ed.insertPicture).toHaveBeenCalledWith(expect.objectContaining({ data: PNG, natural: { width: 40, height: 20 } }), 2)
  })

  it('shares nothing without a caret in the text', async () => {
    const { session } = textSession({ state: { paragraphs: [], selection: null } })
    expect(await composesScrapbookHost(session, editor()).share({ text: 'x', picture: null })).toBe(false)
    expect(session.notice).toHaveBeenCalled()
  })
})

// ------------------------------------------------------------------------------------------------------ computes
function workbook(over: Record<string, unknown> = {}) {
  const session = {
    readOnly: false,
    state: {
      activeSheet: 's1',
      activeSlide: '',
      sheets: [{ id: 's1', name: 'Inputs' }],
      tabs: [{ kind: 'sheet', id: 's1', name: 'Inputs' }, { kind: 'slide', id: 'sl1', name: 'Chart' }],
    },
    tellLookOnly: vi.fn(),
    notice: vi.fn(),
    ...over,
  }
  const view = {
    selected: () => ({ r0: 1, c0: 3, r1: 8, c1: 3 }),
    select: vi.fn(async () => {}),
    showSlide: vi.fn(async () => {}),
    paste: vi.fn(async () => {}),
    insertPicture: vi.fn(async () => 'img1'),
  }
  return { session: session as unknown as Session, view }
}

describe('the scrapbook in computes', () => {
  it('pins to the cells selected, or to the slide on show', () => {
    const { session, view } = workbook()
    expect(sheetsScrapbookHost(session, view).selection()).toEqual({ element: 's1!D2:D9', quote: null })
    session.state.activeSlide = 'sl1'
    expect(sheetsScrapbookHost(session, view).selection()).toEqual({ element: 'sl1', quote: null })
    session.state.activeSlide = ''
    session.state.activeSheet = ''
    expect(sheetsScrapbookHost(session, view).selection()).toBeNull()
  })

  it('names a place by its sheet, and loses it with its sheet', () => {
    const { session, view } = workbook()
    const host = sheetsScrapbookHost(session, view)
    expect(host.label({ element: 's1!D2:D9', quote: null })).toBe('Inputs!D2:D9')
    expect(host.label({ element: 'sl1', quote: null })).toBe('Chart')
    expect(host.alive({ element: 's1!B3', quote: null })).toBe(true)
    expect(host.alive({ element: 's9!B3', quote: null })).toBe(false)
    expect(host.alive({ element: 'sl1', quote: null })).toBe(true)
    expect(host.alive({ element: 'sl9', quote: null })).toBe(false)
  })

  it('goes to a range or a slide', () => {
    const { session, view } = workbook()
    const host = sheetsScrapbookHost(session, view)
    host.goTo({ element: 's1!D2:D9', quote: null })
    expect(view.select).toHaveBeenCalledWith({ sheet: 's1', r0: 1, c0: 3, r1: 8, c1: 3 })
    host.goTo({ element: 'sl1', quote: null })
    expect(view.showSlide).toHaveBeenCalledWith('sl1')
  })

  it('shares the lines into rows and the tabs into columns, and the picture at the cell', async () => {
    const { session, view } = workbook()
    expect(await sheetsScrapbookHost(session, view).share({ text: '2024\t1\r\n2025\t2', picture: PNG })).toBe(true)
    expect(view.paste).toHaveBeenCalledWith([['2024', '1'], ['2025', '2']])
    expect(view.insertPicture).toHaveBeenCalled()
  })

  it('refuses text onto a slide, and anything to a viewer', async () => {
    const onSlide = workbook()
    onSlide.session.state.activeSlide = 'sl1'
    expect(await sheetsScrapbookHost(onSlide.session, onSlide.view).share({ text: 'x', picture: null })).toBe(false)
    expect(onSlide.session.notice).toHaveBeenCalled()
    const viewer = workbook({ readOnly: true })
    expect(await sheetsScrapbookHost(viewer.session, viewer.view).share({ text: 'x', picture: null })).toBe(false)
    expect(viewer.session.tellLookOnly).toHaveBeenCalled()
  })
})

// ------------------------------------------------------------------------------------------------------ creates
function slides(over: Record<string, unknown> = {}) {
  const session = {
    readOnly: false,
    state: {
      activeSlide: 'a',
      selected: null as string | null,
      slides: [{ id: 'a' }, { id: 'b' }],
      objects: { box: { name: 'Caveat', anchor: { holder: 'b' } }, anon: { name: '', anchor: { holder: 'a' } } },
    },
    nameOf: () => undefined,
    showSlide: vi.fn(async () => {}),
    select: vi.fn(async () => {}),
    tellLookOnly: vi.fn(),
    notice: vi.fn(),
    ...over,
  }
  const view = { addText: vi.fn(async () => 't1'), insertPicture: vi.fn(async () => 'img1') }
  return { session: session as unknown as SlideSession, view }
}

describe('the scrapbook in creates', () => {
  it('pins to the object selected, else to the slide on show', () => {
    const { session, view } = slides()
    expect(slidesScrapbookHost(session, view).selection()).toEqual({ element: 'a', quote: null })
    session.state.selected = 'box'
    expect(slidesScrapbookHost(session, view).selection()).toEqual({ element: 'box', quote: null })
  })

  it('names a place by its slide and object, and loses one that is gone', () => {
    const { session, view } = slides()
    const host = slidesScrapbookHost(session, view)
    expect(host.label({ element: 'b', quote: null })).toBe('Slide 2')
    expect(host.label({ element: 'box', quote: null })).toBe('Slide 2 · Caveat')
    expect(host.label({ element: 'anon', quote: null })).toBe('Slide 1 · object')
    expect(host.label({ element: 'gone', quote: null })).toBe('gone')
    expect(host.alive({ element: 'box', quote: null })).toBe(true)
    expect(host.alive({ element: 'gone', quote: null })).toBe(false)
  })

  it('goes to the slide of a place and selects its object', async () => {
    const { session, view } = slides()
    const host = slidesScrapbookHost(session, view)
    host.goTo({ element: 'box', quote: null })
    await Promise.resolve()
    await Promise.resolve()
    expect(session.showSlide).toHaveBeenCalledWith('b')
    expect(session.select).toHaveBeenCalledWith('box')
    host.goTo({ element: 'gone', quote: null })
    expect(session.showSlide).toHaveBeenCalledTimes(1)
  })

  it('shares the words as a new text box and the picture onto the slide', async () => {
    const { session, view } = slides()
    expect(await slidesScrapbookHost(session, view).share({ text: 'Say it\r\nfirst', picture: PNG })).toBe(true)
    expect(view.addText).toHaveBeenCalledWith('Say it\nfirst')
    expect(view.insertPicture).toHaveBeenCalled()
  })

  it('shares nothing without a slide on show, or for a viewer', async () => {
    const none = slides()
    none.session.state.activeSlide = ''
    expect(await slidesScrapbookHost(none.session, none.view).share({ text: 'x', picture: null })).toBe(false)
    const viewer = slides({ readOnly: true })
    expect(await slidesScrapbookHost(viewer.session, viewer.view).share({ text: 'x', picture: null })).toBe(false)
    expect(viewer.session.tellLookOnly).toHaveBeenCalled()
  })
})
