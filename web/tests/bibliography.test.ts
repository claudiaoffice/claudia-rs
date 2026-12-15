// The bibliography of a composes text (E9.15, D2183, D2185): the entries the session holds, an entry added as one step
// (a refusal said where it was typed), and an entry renamed.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import { findEntries, type BibliographyEntry } from '~/lib/bibliography'
import { TextSession } from '~/lib/text-session'
import { FakeServer } from './support/fake-server'

const VICTOR: BibliographyEntry = {
  id: 'e1a2b',
  name: 'Victor et al. 2019',
  named: false,
  key: 'victor2019accelerating',
  type: 'misc',
  authors: ['Victor', 'Geels', 'Sharpe'],
  more_authors: false,
  year: '2019',
  title: 'Accelerating the Low Carbon Transition',
  text: '@misc{victor2019accelerating, …}',
}

const GODEL: BibliographyEntry = { ...VICTOR, id: 'e2', name: 'Gödel 1931', key: 'godel31', authors: ['Gödel'], year: '1931', title: 'Über formal unentscheidbare Sätze' }

describe('finding entries for a citation', () => {
  it('finds them by name, title, key, authors or year, every word, without case or accents', () => {
    const all = [VICTOR, GODEL]
    expect(findEntries(all, '')).toEqual(all)
    expect(findEntries(all, 'godel').map((e) => e.id)).toEqual(['e2'])
    expect(findEntries(all, 'SHARPE 2019').map((e) => e.id)).toEqual(['e1a2b'])
    expect(findEntries(all, 'victor2019')).toEqual([VICTOR])
    expect(findEntries(all, 'carbon 1931')).toEqual([])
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

async function opened(
  add: (params: Record<string, unknown>) => unknown = () => ({ revision: 'main:3', entry: 'e9' }),
  entries = [VICTOR],
  rename: (params: Record<string, unknown>) => unknown = () => ({ revision: 'main:3' }),
  cite: (params: Record<string, unknown>) => unknown = () => ({ revision: 'main:3' }),
) {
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
    rename_bibliography_entry: rename,
    insert_citation: cite,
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
    const add = vi.fn(() => ({ revision: 'main:3', entry: 'e9' }))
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

  it('renames an entry by its id, and gives it back its worked-out name for an empty one', async () => {
    const rename = vi.fn(() => ({ revision: 'main:3' }))
    const { session } = await opened(undefined, [VICTOR], rename)
    await expect(session.renameBibliographyEntry('e1a2b', 'Low carbon')).resolves.toBe(true)
    expect(rename).toHaveBeenCalledWith(expect.objectContaining({ entry: 'e1a2b', name: 'Low carbon', base: 'main:2' }))
    await session.renameBibliographyEntry('e1a2b', '')
    expect(rename).toHaveBeenLastCalledWith(expect.objectContaining({ entry: 'e1a2b', name: '' }))
  })

  it('tells a name another entry has as any refusal is told', async () => {
    const refuse = () => {
      throw new ProtocolError('command_error', 'The bibliography has an entry called “Meadows 1999” already')
    }
    const { session } = await opened(undefined, [VICTOR], refuse)
    await expect(session.renameBibliographyEntry('e1a2b', 'Meadows 1999')).resolves.toBe(false)
    expect(session.state.notice?.text).toContain('Meadows 1999')
  })

  it('cites an entry at the caret by its id, and puts the caret after the citation', async () => {
    const cite = vi.fn(() => ({ revision: 'main:3' }))
    const { session } = await opened(undefined, [VICTOR], undefined, cite)
    session.state.selection = { anchor: { paragraph: 'b1', offset: 0 }, focus: { paragraph: 'b1', offset: 0 } }
    await expect(session.insertCitation(['e1a2b'], 'text')).resolves.toBe(true)
    expect(cite).toHaveBeenCalledWith(expect.objectContaining({ paragraph: 'b1', offset: 0, entries: ['e1a2b'], mode: 'text', base: 'main:2' }))
    expect(session.state.selection?.focus).toEqual({ paragraph: 'b1', offset: 1 })
  })
})
