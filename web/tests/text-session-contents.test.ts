// Tables of contents in a text (E9.31): what the session asks the server to put one in, change or take it away, how it
// follows the events that say what the server did, and how typing, Backspace and Delete treat a table: never as text.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import type { Welcome } from '~/lib/protocol'
import type { Paragraph } from '~/lib/paragraphs'
import type { ContentsEntry, Toc } from '~/lib/contents'
import { TextSession } from '~/lib/text-session'
import { FakeServer } from './support/fake-server'

const WELCOME: Welcome = {
  user: 'ann',
  role: 'owner',
  doc: 'essay',
  app: 'composes',
  branch: 'main',
  revision: 'main:2',
  id: 1,
  color: '#e6194b',
  people: [],
  presence: [],
  checkpoints: [],
  limits: { max_text: 32767 },
  branches: [{ name: 'main', head: 'main:2', active: true, forked_from: null }],
  proposal: null,
  returned: null,
}

const DEFAULT_TOC: Toc = { kind: 'toc', first: 1, last: 3, numbers: true, places: true, leader: 'dots' }
const plain = (id: string, text: string): Paragraph => ({ id, style: 'body', text, runs: text ? [[text.length, 'ann', null]] : [] })
const entry = (target: string, text: string, number: string | null = null): ContentsEntry => ({ target, level: 1, number, text, style: 'contents-1', place: null })
const table = (id: string, entries: ContentsEntry[] = []): Paragraph => ({ ...plain(id, ''), generated: { ...DEFAULT_TOC }, entries })

async function opened(paragraphs: Paragraph[]) {
  const link = new FakeServer('composes', { welcome: WELCOME })
  const answer = { revision: 'main:9' }
  link.handlers = {
    paragraphs: () => ({
      revision: 'main:2',
      styles: [{ id: 'body', name: 'Body text', purpose: '', based_on: null, css: {}, computed: {}, to_name: false }],
      lists: [],
      schemes: [],
      paragraphs,
    }),
    proposals: () => [],
    style_model: () => STYLE_MODEL,
    palette: () => ({ type: 'palette', roles: [], readings: [] }),
    log: () => [],
    chat_log: () => [],
    checkpoints: () => [],
    history: () => ({ can_undo: false, can_redo: false, undo_label: '', redo_label: '' }),
    branches: () => [{ name: 'main', head: 'main:2', active: true, forked_from: null }],
    restore_policy: () => ({ policy: 'consensus' }),
    hold: () => ({}),
    look: () => ({}),
    unlock: () => ({}),
    replace_text: () => ({ ...answer, paragraph: 'b1', offset: 0 }),
    insert_contents: () => ({ ...answer, paragraph: 'toc' }),
    remove_contents: () => answer,
    set_contents: () => answer,
    insert_reference: () => answer,
    set_field: () => answer,
    reference_targets: () => [{ id: 'b1', kind: 'heading', level: 1, number: '1', text: 'Why', name: null }],
  }
  const session = new TextSession(() => link, { retryDelays: [0] })
  await session.open()
  return { link, session }
}

const at = (offset: number, paragraph = 'b1') => ({ paragraph, offset })


beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('knowing the tables of contents', () => {
  it('keeps a table’s options and entries as the server sends them, and follows its events', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), table('toc', [entry('b1', 'Why', '1')]), plain('b2', 'How')])
    expect(session.state.paragraphs[1]!.entries?.map((e) => e.text)).toEqual(['Why'])
    link.push('generated', { type: 'generated', paragraph: 'toc', entries: [entry('b1', 'Why'), entry('b2', 'How')] })
    expect(session.state.paragraphs[1]!.entries?.map((e) => e.target)).toEqual(['b1', 'b2'])
    link.push('paragraph_generated', { type: 'paragraph_generated', paragraph: 'toc', generated: null })
    expect(session.state.paragraphs[1]!.generated).toBeNull()
    expect(session.state.paragraphs[1]!.entries).toBeUndefined()
    link.push('paragraph_generated', { type: 'paragraph_generated', paragraph: 'b2', generated: DEFAULT_TOC })
    await vi.runAllTimersAsync()
    expect(link.calls.filter((c) => c.method === 'paragraphs')).toHaveLength(2) // a paragraph with text cannot be one: reload
  })

  it('knows when the caret is on a table', async () => {
    const { session } = await opened([plain('b1', 'Why'), table('toc')])
    expect(session.currentContents()).toBeNull()
    session.setSelection(at(0, 'toc'))
    expect(session.currentContents()?.id).toBe('toc')
  })
})

describe('putting one in, changing and taking it away', () => {
  it('asks for a table after the caret’s paragraph and puts the caret on it', async () => {
    const { session, link } = await opened([plain('b1', 'Why')])
    session.setSelection(at(2))
    await session.insertContents()
    expect(link.sent('insert_contents')).toEqual([{ paragraph: 'b1', base: 'main:2' }])
    expect(session.state.selection?.focus).toEqual(at(0, 'toc'))
  })

  it('sends other options and asks for a table to be taken away', async () => {
    const { session, link } = await opened([table('toc')])
    await session.setContents('toc', { ...DEFAULT_TOC, last: 2 })
    expect(link.sent('set_contents')).toEqual([{ paragraph: 'toc', options: { ...DEFAULT_TOC, last: 2 }, base: 'main:2' }])
    await session.removeContents('toc')
    expect(link.sent('remove_contents')).toEqual([{ paragraph: 'toc', base: 'main:2' }])
  })
})

describe('a table is never text', () => {
  it('refuses typing and pasting on a table, with a word why', async () => {
    const { session, link } = await opened([table('toc')])
    session.setSelection(at(0, 'toc'))
    session.type('x')
    session.paste('words')
    await vi.runAllTimersAsync()
    expect(session.state.pending).toBeNull()
    expect(link.sent('replace_text')).toEqual([])
  })

  it('Backspace after a table selects it, a second Backspace takes it away', async () => {
    const { session, link } = await opened([table('toc'), plain('b1', 'Why')])
    session.setSelection(at(0))
    session.deleteBackward()
    await vi.runAllTimersAsync()
    expect(session.state.selection?.focus).toEqual(at(0, 'toc'))
    expect(link.sent('replace_text')).toEqual([])
    session.deleteBackward()
    await vi.runAllTimersAsync()
    expect(link.sent('remove_contents')).toEqual([{ paragraph: 'toc', base: 'main:2' }])
  })

  it('Delete before a table selects it too', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), table('toc')])
    session.setSelection(at(3))
    session.deleteForward()
    await vi.runAllTimersAsync()
    expect(session.state.selection?.focus).toEqual(at(0, 'toc'))
    expect(link.sent('replace_text')).toEqual([])
  })
})

describe('references (step H)', () => {
  const F = '\ufffc'
  const referring = (): Paragraph => ({ ...plain('b2', `see ${F}`), fields: [{ kind: 'ref', target: 'b1', show: 'number' }], shown: [{ text: '1', state: 'ok' }] })

  it('lists the targets, puts a reference at the caret and puts the caret after it', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), plain('b2', 'see ')])
    expect((await session.referenceTargets('why')).map((t) => t.id)).toEqual(['b1'])
    session.setSelection(at(4, 'b2'))
    await session.insertReference('b1', 'number')
    expect(link.sent('insert_reference')).toEqual([{ paragraph: 'b2', offset: 4, target: 'b1', show: 'number', base: 'main:2' }])
    expect(session.state.selection?.focus).toEqual(at(5, 'b2'))
  })

  it('finds the reference at a place, changes what it shows, and pastes no U+FFFC', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), referring()])
    expect(session.referenceAt(at(4, 'b2'))).toMatchObject({ paragraph: 'b2', index: 0, field: { target: 'b1' }, shown: { text: '1' } })
    expect(session.referenceAt(at(0, 'b2'))).toBeNull()
    await session.setFieldShow('b2', 0, 'text')
    expect(link.sent('set_field')).toEqual([{ paragraph: 'b2', index: 0, show: 'text', base: 'main:2' }])
    session.setSelection(at(0, 'b1'))
    session.paste(`a${F}b`)
    await vi.runAllTimersAsync()
    expect(link.sent('replace_text').at(-1)).toMatchObject({ text: 'ab' })
  })

  it('Backspace after a reference selects it first, so it is not lost by a slip', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), referring()])
    session.setSelection(at(5, 'b2'))
    session.deleteBackward()
    await vi.runAllTimersAsync()
    expect(session.state.selection).toEqual({ anchor: at(4, 'b2'), focus: at(5, 'b2') })
    expect(link.sent('replace_text')).toEqual([])
  })
})

describe('typing while the paragraph after a table of contents is being made (UX-109)', () => {
  it('writes what was typed from the table in the new paragraph, the first key too', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), table('toc')])
    link.handlers.add_paragraph_after = () => ({ revision: 'main:3', paragraph: 'new' })
    link.handlers.paragraphs = () => ({ revision: 'main:3', styles: [], lists: [], schemes: [], paragraphs: [plain('b1', 'Why'), table('toc'), plain('new', '')] })
    session.setSelection(at(0, 'toc'))
    const made = session.addParagraphAfter('toc')
    session.type('N') // the answer has not come yet
    await vi.runAllTimersAsync()
    await made
    await session.flush()
    expect(link.sent('replace_text').map((r: any) => [r.paragraph, r.text])).toEqual([['new', 'N']])
  })

  it('still refuses, in words, typing that ends up in a table', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), table('toc')])
    session.setSelection(at(0, 'toc'))
    session.type('N')
    await vi.runAllTimersAsync()
    expect(session.state.notice?.text).toContain('takes no typing')
    link.handlers.add_paragraph_after = () => { throw new Error('no') }
    const made = session.addParagraphAfter('toc') // refused: the caret stays in the table
    session.type('N')
    await vi.runAllTimersAsync()
    await made
    expect(link.sent('replace_text')).toEqual([])
  })

  it('leaves the caret where it was moved meanwhile, and makes no second paragraph', async () => {
    const { session, link } = await opened([plain('b1', 'Why'), table('toc')])
    link.handlers.add_paragraph_after = () => ({ revision: 'main:3', paragraph: 'new' })
    link.handlers.paragraphs = () => ({ revision: 'main:3', styles: [], lists: [], schemes: [], paragraphs: [plain('b1', 'Why'), table('toc'), plain('new', '')] })
    session.setSelection(at(0, 'toc'))
    const first = session.addParagraphAfter('toc')
    session.setSelection(at(1))
    await vi.runAllTimersAsync()
    await first
    expect(session.state.selection?.focus).toEqual(at(1))
    void session.addParagraphAfter('toc') // asked for before the page had the first one
    await vi.runAllTimersAsync()
    expect(link.sent('add_paragraph_after')).toHaveLength(1)
    expect(session.state.selection?.focus).toEqual(at(0, 'new'))
  })
})
