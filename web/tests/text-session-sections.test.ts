// The sections of a text in the session (E9.12): worked out from the paragraphs the page holds, moved by asking the
// server for one step, and a move refused at a colleague's place said with the colleague's name (D1980, D1981).
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import type { Paragraph } from '~/lib/paragraphs'
import { TextSession } from '~/lib/text-session'
import { FakeServer } from './support/fake-server'

const WELCOME: Welcome = {
  user: 'ann',
  role: 'owner',
  doc: 'study',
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

const view = (id: string, heading: number | null = null) => ({ id, name: id, purpose: '', based_on: null, css: {}, computed: {}, to_name: false, heading })
const STYLES = [view('body'), view('title', 0), view('heading-1', 1), view('heading-2', 2)]
const para = (id: string, style: string, text: string): Paragraph => ({ id, style, text, runs: [[text.length, 'ann', null]] })
const TEXT = [
  para('b1', 'title', 'Field study'),
  para('b3', 'heading-1', 'Introduction'),
  para('b4', 'body', 'Why gardens.'),
  para('b5', 'heading-1', 'Methods'),
  para('b6', 'heading-2', 'Sites'),
  para('b10', 'heading-1', 'Results'),
]

async function opened(move: () => unknown = () => ({ revision: 'main:3' })) {
  const link = new FakeServer('composes', { welcome: WELCOME })
  link.handlers = {
    paragraphs: () => ({ revision: 'main:2', styles: STYLES, lists: [], schemes: [], paragraphs: TEXT.map((p) => ({ ...p })) }),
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
    move_section: move,
    set_style: () => ({ revision: 'main:3' }),
  }
  const session = new TextSession(() => link, { retryDelays: [0] })
  await session.open()
  return { link, session }
}

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('the sections of the text in the session', () => {
  it('are worked out from the paragraphs held, and follow a move the server tells of', async () => {
    const { session, link } = await opened()
    expect(session.sections().map((s) => [s.heading, s.level, s.last])).toEqual([
      ['b3', 1, 'b4'],
      ['b5', 1, 'b6'],
      ['b6', 2, 'b6'],
      ['b10', 1, 'b10'],
    ])
    link.push('move', { type: 'move', first: 'b5', last: 'b6', before: 'b3' })
    expect(session.sections().map((s) => s.heading)).toEqual(['b5', 'b6', 'b3', 'b10'])
  })

  it('asks for one move, before a heading or to the end', async () => {
    const { session, link } = await opened()
    expect(await session.moveSection('b5', 'b3')).toBe(true)
    expect(await session.moveSection('b3', null)).toBe(true)
    expect(link.sent('move_section')).toEqual([
      { heading: 'b5', before: 'b3', base: 'main:2' },
      { heading: 'b3', base: 'main:2' },
    ])
  })

  it('says who is writing where the section would land', async () => {
    const { session, link } = await opened(() => {
      throw new ProtocolError('locked', 'held')
    })
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [{ kind: 'text', paragraph: 'b3', start: 0, end: 4 }], locked: true } })
    expect(await session.moveSection('b10', 'b3')).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'ben is writing right here. Drop elsewhere, or wait a moment.' })
    expect(await session.moveSection('b10', 'b5')).toBe(false)
    expect(session.state.notice?.text).toBe('Somebody is writing right here. Drop elsewhere, or wait a moment.')
  })

  it('tells which colleagues write in which section; a colleague who only looks is not writing', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [{ kind: 'text', paragraph: 'b4', start: 0, end: 4 }], locked: true } })
    link.push('ephemeral', { kind: 'presence', sender: 'carl', data: { regions: [{ kind: 'text', paragraph: 'b6', start: 0, end: 1 }] } })
    expect([...session.sectionWriters()]).toEqual([['b3', ['ben']]])
  })

  it('promotes and demotes a heading by the built-in style one level up or down, and not past level 1', async () => {
    const { session, link } = await opened()
    expect(await session.changeHeadingLevel('b6', -1)).toBe(true)
    expect(await session.changeHeadingLevel('b5', 1)).toBe(true)
    expect(await session.changeHeadingLevel('b3', -1)).toBe(false)
    expect(link.sent('set_style')).toEqual([
      { paragraph: 'b6', style: 'heading-1', base: 'main:2' },
      { paragraph: 'b5', style: 'heading-2', base: 'main:2' },
    ])
  })
})
