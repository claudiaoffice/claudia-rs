// Stating languages in a text (E17.7, D1843, D1858): what the session asks the server when a person states the language
// of a paragraph or a few words, or takes the paragraph gloss, and what it reads of the languages stated.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import type { Welcome } from '~/lib/protocol'
import type { Paragraph, Run } from '~/lib/paragraphs'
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

const plain = (id: string, text: string, runs: Run[] = text ? [[text.length, 'ann', null]] : [], language?: string): Paragraph => ({
  id,
  style: 'body',
  text,
  runs,
  ...(language ? { language } : {}),
})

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
    set_paragraph_language: () => answer,
    set_words_language: () => answer,
  }
  const session = new TextSession(() => link, { retryDelays: [0] })
  await session.open()
  return { link, session }
}

const at = (offset: number, paragraph = 'b1') => ({ paragraph, offset })

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('stating a paragraph’s language', () => {
  it('states the paragraphs of the selection in one request, and the document’s again with null', async () => {
    const { session, link } = await opened([plain('b1', 'one'), plain('b2', 'two'), plain('b3', 'three')])
    session.setSelection(at(1), at(2, 'b2'))
    await session.setParagraphLanguage('en')
    await session.setParagraphLanguage(null)
    expect(link.sent('set_paragraph_language')).toEqual([
      { paragraphs: ['b1', 'b2'], language: 'en', base: 'main:2' },
      { paragraphs: ['b1', 'b2'], language: null, base: 'main:2' },
    ])
  })

  it('reads the language of the paragraph with the cursor, and nothing stated as null', async () => {
    const { session } = await opened([plain('b1', 'one', undefined, 'en-GB'), plain('b2', 'two')])
    session.setSelection(at(1))
    expect(session.paragraphLanguage()).toBe('en-GB')
    session.setSelection(at(1, 'b2'))
    expect(session.paragraphLanguage()).toBeNull()
  })
})

describe('stating a few words’ language', () => {
  it('states the words selected across paragraphs, in code points', async () => {
    const { session, link } = await opened([plain('b1', '😀 take care'), plain('b2', 'and more')])
    session.setSelection(at(3), at(3, 'b2'))
    await session.setWordsLanguage('en')
    expect(link.sent('set_words_language')).toEqual([
      { ranges: [{ paragraph: 'b1', start: 2, end: 11 }, { paragraph: 'b2', start: 0, end: 3 }], language: 'en', base: 'main:2' },
    ])
  })

  it('a cursor states the word it is in, or nothing when asked not to', async () => {
    const { session, link } = await opened([plain('b1', 'Sie sagte Adress')])
    session.setSelection(at(12))
    await session.setWordsLanguage('zxx')
    await session.setWordsLanguage('en', false)
    expect(link.sent('set_words_language')).toEqual([{ ranges: [{ paragraph: 'b1', start: 10, end: 16 }], language: 'zxx', base: 'main:2' }])
  })

  it('reads the language the words selected state: one, none, or several', async () => {
    const runs: Run[] = [[4, 'ann', null], [4, 'ann', null, 'en'], [4, 'ann', null, 'fr']]
    const { session } = await opened([plain('b1', 'abc defg hijk', runs)])
    session.setSelection(at(5), at(7))
    expect(session.wordsLanguage()).toBe('en')
    session.setSelection(at(0), at(2))
    expect(session.wordsLanguage()).toBeNull()
    session.setSelection(at(5), at(10))
    expect(session.wordsLanguage()).toBeUndefined()
  })

  it('sends nothing for a viewer', async () => {
    const { session, link } = await opened([plain('b1', 'one')])
    session.state.me.role = 'viewer'
    session.setSelection(at(0), at(3))
    await session.setWordsLanguage('en')
    await session.setParagraphLanguage('en')
    expect([...link.sent('set_words_language'), ...link.sent('set_paragraph_language')]).toEqual([])
  })
})

describe('taking the paragraph gloss', () => {
  it('sends the step the gloss offers, and nothing for a step it does not know', async () => {
    const { session, link } = await opened([plain('b1', 'the house is my house')])
    await session.takeGlossAction({ action: { label: { template: '', params: {} }, method: 'set_paragraph_language', params: { paragraphs: ['b1'], language: 'en' } } })
    await session.takeGlossAction({ action: { label: { template: '', params: {} }, method: 'delete_everything', params: {} } })
    await session.takeGlossAction({ action: null })
    expect(link.sent('set_paragraph_language')).toEqual([{ paragraphs: ['b1'], language: 'en', base: 'main:2' }])
    expect(link.sent('delete_everything' as never)).toEqual([])
  })
})
