// The bibliography of a composes text (E9.15, D2183): the line that names an entry, the entries the session holds, and
// an entry added as one step, a refusal said where it was typed.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import { authorLine, entryLine, type BibliographyEntry } from '~/lib/bibliography'
import { TextSession } from '~/lib/text-session'
import { FakeServer } from './support/fake-server'

const VICTOR: BibliographyEntry = {
  key: 'victor2019accelerating',
  type: 'misc',
  authors: ['Victor', 'Geels', 'Sharpe'],
  more_authors: false,
  year: '2019',
  title: 'Accelerating the Low Carbon Transition',
  text: '@misc{victor2019accelerating, …}',
}

describe('the line that names an entry', () => {
  it('names one, two and three authors and the year', () => {
    expect(entryLine({ ...VICTOR, authors: ['IPCC'], year: '2022' })).toBe('IPCC · 2022')
    expect(entryLine({ ...VICTOR, authors: ['Victor', 'Geels'] })).toBe('Victor & Geels · 2019')
    expect(entryLine(VICTOR)).toBe('Victor, Geels & Sharpe · 2019')
  })

  it('says et al. after the first of more than three, or of a list that ends in "and others"', () => {
    expect(authorLine({ authors: ['A', 'B', 'C', 'D'], more_authors: false })).toBe('A et al.')
    expect(authorLine({ authors: ['Gödel'], more_authors: true })).toBe('Gödel et al.')
  })

  it('is the citation key when the entry names neither authors nor a year', () => {
    expect(entryLine({ ...VICTOR, authors: [], year: '' })).toBe('victor2019accelerating')
    expect(entryLine({ ...VICTOR, authors: [] })).toBe('2019')
  })
})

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

async function opened(add: (params: Record<string, unknown>) => unknown = () => ({ revision: 'main:3' }), entries = [VICTOR]) {
  const link = new FakeServer('composes', { welcome: WELCOME })
  link.handlers = {
    paragraphs: () => ({ revision: 'main:2', styles: [], lists: [], schemes: [], paragraphs: [{ id: 'b1', style: 'body', text: '', runs: [] }] }),
    proposals: () => [],
    style_model: () => STYLE_MODEL,
    palette: () => ({ type: 'palette', roles: [], readings: [] }),
    log: () => [],
    chat_log: () => [],
    checkpoints: () => [],
    history: () => ({ can_undo: false, can_redo: false, undo_label: '', redo_label: '' }),
    branches: () => [{ name: 'main', head: 'main:2', active: true, forked_from: null }],
    restore_policy: () => ({ policy: 'consensus' }),
    look: () => ({}),
    bibliography: () => ({ entries }),
    add_bibliography_entry: add,
  }
  const session = new TextSession(() => link, { retryDelays: [0] })
  await session.open()
  return { link, session }
}

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

describe('the bibliography in the session', () => {
  it('is read when the text opens, and follows what the server tells of it', async () => {
    const { session, link } = await opened()
    expect(session.state.bibliography.map((e) => e.key)).toEqual(['victor2019accelerating'])
    link.push('bibliography', { type: 'bibliography', entries: [] })
    expect(session.state.bibliography).toEqual([])
  })

  it('is empty for a server that has none', async () => {
    const { session } = await opened(undefined, [])
    expect(session.state.bibliography).toEqual([])
  })

  it('adds an entry as the BibTeX typed, based on the revision she sees', async () => {
    const add = vi.fn(() => ({ revision: 'main:3' }))
    const { session } = await opened(add)
    await expect(session.addBibliographyEntry('@book{k, title = {T}}')).resolves.toBeNull()
    expect(add).toHaveBeenCalledWith(expect.objectContaining({ bibtex: '@book{k, title = {T}}', base: 'main:2' }))
  })

  it('gives back the sentence of an entry the server refuses, and tells nothing elsewhere', async () => {
    const refuse = () => {
      throw new ProtocolError('command_error', 'A comma or the closing brace is missing on line 2')
    }
    const { session } = await opened(refuse)
    await expect(session.addBibliographyEntry('@book{k title}')).resolves.toBe('A comma or the closing brace is missing on line 2')
    expect(session.state.notice).toBeNull()
  })

  it('tells any other failure the usual way', async () => {
    const fail = () => {
      throw new ProtocolError('closed', 'gone')
    }
    const { session } = await opened(fail)
    await expect(session.addBibliographyEntry('@book{k}')).resolves.toBe('')
    expect(session.state.notice?.text).toBe('Not connected to the server.')
  })
})
