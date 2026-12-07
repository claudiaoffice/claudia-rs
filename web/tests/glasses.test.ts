// Her glasses in a text (E17.6, E17.3; D1840, D1841, D1842, D1851, D1857): which glosses are drawn, in which units,
// from gloss to gloss, what a gloss says, and where her choice is kept.
import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'
import {
  actionOf,
  dismissalOf,
  glassesKey,
  glassesOf,
  glossesAt,
  glossesToDraw,
  isParagraphGloss,
  nextGloss,
  noteOf,
  readKept,
  storeKept,
  viewsOf,
  type Dismissal,
  type GlassesLink,
  type GlossFrame,
  type WireGloss,
} from '~/lib/glasses'

const wire = (start: number, end: number, words: string, extra: Partial<WireGloss> = {}): WireGloss => ({
  glasses: 'spelling',
  start,
  end,
  words,
  kind: 'misspelled',
  note: { template: '“{word}” is not a {language} word', params: { word: words, language: 'de' } },
  language: 'de',
  degree: null,
  alternatives: true,
  ...extra,
})
const frame = (paragraph: string, text: string, glosses: WireGloss[]): GlossFrame => ({ paragraph, text, glosses })

class Memory {
  items = new Map<string, string>()
  getItem = (k: string) => this.items.get(k) ?? null
  setItem = (k: string, v: string) => void this.items.set(k, v)
}

describe('which glosses are drawn', () => {
  it('turns code points into the page’s units', () => {
    // "😀" is one code point and two UTF-16 units: a gloss after it moves one unit on
    const [g] = viewsOf(frame('b1', '😀 Adress', [wire(2, 8, 'Adress')]))
    expect([g!.start, g!.end]).toEqual([3, 9])
    expect(g!.at).toEqual({ start: 2, end: 8 })
    expect(g!.id).toBe('b1:spelling:2:Adress')
  })

  it('draws a paragraph’s glosses only while its text is what they were read from, and nothing of hers is unsent', () => {
    const frames = { b1: frame('b1', 'meine Adress', [wire(6, 12, 'Adress')]), b2: frame('b2', 'old', [wire(0, 3, 'old')]) }
    const paragraphs = [
      { id: 'b1', text: 'meine Adress' },
      { id: 'b2', text: 'new' },
    ]
    expect(glossesToDraw(frames, paragraphs, () => false).map((g) => g.words)).toEqual(['Adress'])
    expect(glossesToDraw(frames, paragraphs, (p) => p === 'b1')).toEqual([])
  })

  it('finds the glosses at a place, touching it from either side', () => {
    const glosses = viewsOf(frame('b1', 'meine Adress ist', [wire(6, 12, 'Adress')]))
    expect(glossesAt(glosses, { paragraph: 'b1', offset: 6 })).toHaveLength(1)
    expect(glossesAt(glosses, { paragraph: 'b1', offset: 12 })).toHaveLength(1)
    expect(glossesAt(glosses, { paragraph: 'b1', offset: 13 })).toHaveLength(0)
    expect(glossesAt(glosses, { paragraph: 'b2', offset: 6 })).toHaveLength(0)
  })
})

describe('from gloss to gloss (Alt+F7, Alt+Shift+F7)', () => {
  const glosses = [...viewsOf(frame('b1', 'aa bb cc', [wire(0, 2, 'aa'), wire(6, 8, 'cc')])), ...viewsOf(frame('b2', 'dd', [wire(0, 2, 'dd')]))]
  const order = (p: string) => ['b1', 'b2'].indexOf(p)

  it('goes on in the order of the text, and round', () => {
    expect(nextGloss(glosses, null, 1, order)?.words).toBe('aa')
    expect(nextGloss(glosses, { paragraph: 'b1', offset: 0 }, 1, order)?.words).toBe('cc')
    expect(nextGloss(glosses, { paragraph: 'b1', offset: 6 }, 1, order)?.words).toBe('dd')
    expect(nextGloss(glosses, { paragraph: 'b2', offset: 0 }, 1, order)?.words).toBe('aa')
  })

  it('goes back too, and round', () => {
    expect(nextGloss(glosses, null, -1, order)?.words).toBe('dd')
    expect(nextGloss(glosses, { paragraph: 'b2', offset: 0 }, -1, order)?.words).toBe('cc')
    expect(nextGloss(glosses, { paragraph: 'b1', offset: 0 }, -1, order)?.words).toBe('dd')
    expect(nextGloss([], null, 1, order)).toBeNull()
  })
})

describe('what a gloss says', () => {
  it('says the note in her language and names the language as the browser does', () => {
    const t = (template: string, params?: Record<string, string | number>) => template.replace(/\{(\w+)\}/g, (_, k: string) => String(params?.[k]))
    expect(noteOf(wire(0, 6, 'Adress'), t, 'en')).toBe('“Adress” is not a German word')
    expect(noteOf(wire(0, 6, 'Adress'), t, 'de')).toBe('“Adress” is not a Deutsch word')
    expect(noteOf({ ...wire(0, 6, 'x'), language: null, note: { template: 'plain', params: {} } }, t, 'en')).toBe('plain')
  })

  it('names what a dismissal names, in the server’s units', () => {
    const [g] = viewsOf(frame('b1', '😀 Adress', [wire(2, 8, 'Adress')]))
    expect(dismissalOf(g!)).toEqual({ glasses: 'spelling', paragraph: 'b1', start: 2, end: 8, words: 'Adress' })
  })
})

describe('the paragraph gloss (E17.7)', () => {
  const t = (template: string, params?: Record<string, string | number>) => template.replace(/\{(\w+)\}/g, (_, k: string) => String(params?.[k]))
  const whole = wire(0, 13, 'the house is', {
    kind: 'language',
    language: 'en',
    alternatives: false,
    note: { template: 'This paragraph seems to be {language}', params: { language: 'en' } },
    action: { label: { template: 'Set its language to {language}', params: { language: 'en' } }, method: 'set_paragraph_language', params: { paragraphs: ['b1'], language: 'en' } },
  })

  it('says its step in her language, and a word’s gloss has none', () => {
    expect(actionOf(whole, t, 'en')).toBe('Set its language to English')
    expect(actionOf(wire(0, 6, 'Adress'), t, 'en')).toBeNull()
    expect(isParagraphGloss(whole)).toBe(true)
  })

  it('comes after the gloss of the word it is opened at', () => {
    const views = viewsOf(frame('b1', 'the house is', [whole, wire(4, 9, 'house')]))
    expect(glossesAt(views, { paragraph: 'b1', offset: 5 }).map((g) => g.kind)).toEqual(['misspelled', 'language'])
  })
})

describe('kept in this browser (D1857)', () => {
  it('keeps her glasses per server and document', () => {
    const storage = new Memory()
    storeKept('h', 'd', { on: ['spelling'], dismissed: [{ glasses: 'spelling', paragraph: 'b1', start: 0, end: 1, words: 'x' }] }, storage)
    expect(storage.getItem(glassesKey('h', 'd'))).toContain('spelling')
    expect(readKept('h', 'd', storage).on).toEqual(['spelling'])
    expect(readKept('h', 'other', storage)).toEqual({ on: [], dismissed: [] })
  })

  it('reads nothing kept, or anything else, as no glasses on', () => {
    const storage = new Memory()
    storage.setItem(glassesKey('h', 'd'), '{not json')
    expect(readKept('h', 'd', storage)).toEqual({ on: [], dismissed: [] })
    storage.setItem(glassesKey('h', 'd'), JSON.stringify({ on: ['spelling', 3], dismissed: [{ glasses: 'spelling' }, 'x'] }))
    expect(readKept('h', 'd', storage)).toEqual({ on: ['spelling'], dismissed: [] })
  })
})

function link(kept: 'document' | 'browser', stored: { on: string[]; dismissed: Dismissal[] } = { on: [], dismissed: [] }) {
  const session = {
    state: reactive({ me: { role: 'editor' }, host: 'h', doc: 'd', glosses: {} as Record<string, GlossFrame> }),
    glassesState: vi.fn(async () => ({ ...stored, kept })),
    wearGlasses: vi.fn(async () => true),
    glossAlternatives: vi.fn(async () => ['Adresse']),
    dismissGloss: vi.fn(async () => true),
  }
  return session satisfies GlassesLink
}

describe('the glasses of a window', () => {
  it('puts on what her private notes keep when the document opens', async () => {
    const session = link('document', { on: ['spelling'], dismissed: [] })
    const store = glassesOf(session, new Memory())
    await store.load()
    expect(session.wearGlasses).toHaveBeenCalledWith(['spelling'], [])
    expect(store.wearing('spelling')).toBe(true)
    expect(store.state.kept).toBe('document')
  })

  it('puts on what this browser keeps for a viewer, and keeps a change there', async () => {
    const storage = new Memory()
    storeKept('h', 'd', { on: ['spelling'], dismissed: [] }, storage)
    const session = link('browser')
    const store = glassesOf(session, storage)
    await store.load()
    expect(store.wearing('spelling')).toBe(true)
    await store.toggle('spelling')
    expect(store.wearing('spelling')).toBe(false)
    expect(readKept('h', 'd', storage).on).toEqual([])
  })

  it('keeps a copy in this browser, for a window that comes back without the key to her private notes', async () => {
    const storage = new Memory()
    await glassesOf(link('document', { on: ['spelling'], dismissed: [] }), storage).load()
    expect(readKept('h', 'd', storage).on).toEqual(['spelling'])
    const again = link('browser') // the server restarted: the window reconnects, no login, no key
    await glassesOf(again, storage).load()
    expect(again.wearGlasses).toHaveBeenCalledWith(['spelling'], [])
  })

  it('wears nothing in a document opened the first time, and F7 puts spelling on', async () => {
    const session = link('document')
    const store = glassesOf(session, new Memory())
    await store.load()
    expect(session.wearGlasses).not.toHaveBeenCalled()
    await store.toggle('spelling')
    expect(session.wearGlasses).toHaveBeenLastCalledWith(['spelling'], [])
  })

  it('takes a second F7 before the first is answered as the next toggle, not the same one again', async () => {
    const session = link('document')
    const store = glassesOf(session, new Memory())
    await store.load()
    await Promise.all([store.toggle('spelling'), store.toggle('spelling'), store.toggle('spelling')])
    expect(session.wearGlasses.mock.calls.map(([on]) => on)).toEqual([['spelling'], [], ['spelling']])
    expect(store.wearing('spelling')).toBe(true)
  })

  it('taking glasses off drops what was dismissed with them (D1842)', async () => {
    const session = link('browser')
    const storage = new Memory()
    const store = glassesOf(session, storage)
    await store.load()
    await store.toggle('spelling')
    const [g] = viewsOf(frame('b1', 'Adress', [wire(0, 6, 'Adress')]))
    await store.dismiss(g!)
    expect(store.state.dismissed).toHaveLength(1)
    expect(readKept('h', 'd', storage).dismissed).toHaveLength(1)
    await store.toggle('spelling')
    expect(store.state.dismissed).toEqual([])
  })

  it('asks for alternatives once per gloss, and never for a gloss that has none', async () => {
    const session = link('document')
    const store = glassesOf(session, new Memory())
    const [g] = viewsOf(frame('b1', 'Adress', [wire(0, 6, 'Adress')]))
    expect(await store.alternatives(g!)).toEqual(['Adresse'])
    expect(await store.alternatives(g!)).toEqual(['Adresse'])
    expect(session.glossAlternatives).toHaveBeenCalledTimes(1)
    const [none] = viewsOf(frame('b1', 'x', [wire(0, 1, 'x', { alternatives: false })]))
    expect(await store.alternatives(none!)).toEqual([])
    expect(session.glossAlternatives).toHaveBeenCalledTimes(1)
  })

  it('is one store per window', () => {
    const session = link('document')
    expect(glassesOf(session)).toBe(glassesOf(session))
  })

  it('leaves everything as it was when the server says no', async () => {
    const session = { ...link('document'), glassesState: vi.fn(async () => false as const), wearGlasses: vi.fn(async () => false) }
    const store = glassesOf(session, new Memory())
    await store.load()
    expect(store.state.kept).toBeNull()
    await store.toggle('spelling')
    expect(store.wearing('spelling')).toBe(false)
  })
})

const source = (name: string) => readFileSync(new URL(`../app/components/${name}`, import.meta.url), 'utf8')

describe('what is not hers (D1857)', () => {
  it('leaves the browser’s own spell checker off in a text, its tables and its text boxes, glasses on or off', () => {
    for (const name of ['TextEditor.vue', 'TableView.vue', 'ParagraphEditor.vue']) {
      const text = source(name)
      const editable = (text.match(/contenteditable="(?:true|plaintext-only)"|:contenteditable=|<textarea\s/g) ?? []).length
      expect(editable, name).toBeGreaterThan(0)
      expect((text.match(/spellcheck="false"/g) ?? []).length, name).toBe(editable)
      expect(text, name).not.toMatch(/spellcheck="true"|:spellcheck=/)
    }
  })

  it('draws glosses only in her editor: the print preview has none', () => {
    expect(source('PrintPreview.vue')).not.toMatch(/gloss/i)
  })
})
