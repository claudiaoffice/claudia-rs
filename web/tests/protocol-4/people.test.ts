import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { emptyPeople, locksOf, People, type PeopleState } from '~/lib/protocol-4/people'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { Region, Welcome } from '~/lib/protocol-4.generated'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { flush } from './manual-time'

const BEN = { id: 7, user: 'Ben', color: '#3cb44b' }
const QUICK: Region = { text: { from: ['b7', 1], to: ['b7', 5] } }
const BROWN: Region = { text: { from: ['a3', 11], to: ['a3', 15] } }

async function welcomed(welcome: Welcome = WELCOME) {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  const answer = window.connect()
  socket.open()
  socket.answer(1, welcome)
  const state: PeopleState = reactive(emptyPeople())
  const people = new People(state)
  people.welcome(await answer, window)
  return { socket, window, state, people }
}

describe('who is on the document, from protocol 4', () => {
  it('[must not break: E18.2] shows who the welcome says is here, and the words they lock', async () => {
    const { state } = await welcomed({ ...WELCOME, people: [BEN], presence: [{ user: 'Ben', regions: [QUICK], locked: true }] })
    expect(state.people).toEqual([BEN])
    expect(locksOf(state)).toEqual([{ user: 'Ben', own: false, char_ranges: [QUICK.text] }])
  })

  it('adds a window that joins once, and forgets one that leaves with where it was', async () => {
    const { socket, state } = await welcomed()
    socket.push('joined', BEN)
    socket.push('joined', BEN)
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [QUICK], locked: true } })
    expect(state.people).toEqual([BEN])
    socket.push('left', { id: 7, user: 'Ben' })
    expect(state.people).toEqual([])
    expect(state.presence).toEqual({})
  })

  it('keeps where someone is while another of their windows stays', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN, { ...BEN, id: 8 }] })
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [BROWN], locked: false } })
    socket.push('left', { id: 7, user: 'Ben' })
    expect(state.presence).toEqual({ Ben: { regions: [BROWN], locked: false } })
  })

  it('follows presence: a caret moved, words locked, then nothing shown', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN] })
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [BROWN], locked: false } })
    expect(locksOf(state)).toEqual([])
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [QUICK], locked: true } })
    expect(locksOf(state)).toEqual([{ user: 'Ben', own: false, char_ranges: [QUICK.text] }])
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [], locked: false } })
    expect(state.presence).toEqual({})
  })

  it('keeps the previews the device sends as one set, replacing the set before', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN] })
    const bens = { id: 'p1', user: 'Ben', own_window: false, after: ['a3', 9] as [string, number], char_range: QUICK.text, text: 'quickx', caret: 6 }
    const own = { id: 'p2', user: 'Ana', own_window: true, after: null, char_range: null, text: 'Hi', caret: 2 }
    socket.push('previews', { items: [bens, own] })
    expect(state.previews).toEqual([bens, own])
    socket.push('previews', { items: [own] })
    expect(state.previews).toEqual([own])
    socket.push('previews', { items: [] })
    expect(state.previews).toEqual([])
  })

  it('[must not break: E18.3] keeps the held words and the other windows the device sends as sets, and refuses from the character before the held words', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN] })
    const own = { id: '~1', user: 'Ana', own_window: true, after: ['a3', 10] as [string, number], char_range: BROWN.text }
    const emptied = { id: '~2', user: 'Ben', own_window: false, after: ['a3', 20] as [string, number], char_range: null }
    const head = { id: '~3', user: 'Ben', own_window: false, after: null, char_range: null }
    socket.push('held', { items: [own, emptied, head] })
    expect(state.held).toEqual([own, emptied, head])
    expect(locksOf(state)).toEqual([
      { user: 'Ana', own: true, char_ranges: [{ from: ['a3', 10], to: ['a3', 15] }] },
      { user: 'Ben', own: false, char_ranges: [{ from: ['a3', 20], to: ['a3', 20] }] },
    ])
    const place = { id: '2', user: 'Ana', own_window: true, caret: { after: null }, selection: null }
    socket.push('people', { items: [place] })
    expect(state.places).toEqual([place])
    socket.push('held', { items: [] })
    socket.push('people', { items: [] })
    expect(state).toMatchObject({ held: [], places: [] })
  })

  it('refuses where the other window holds words and where a peer locks them, both at once', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN] })
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [QUICK], locked: true } })
    socket.push('held', { items: [{ id: '~1', user: 'Ana', own_window: true, after: null, char_range: BROWN.text }] })
    expect(locksOf(state)).toEqual([
      { user: 'Ana', own: true, char_ranges: [BROWN.text] },
      { user: 'Ben', own: false, char_ranges: [QUICK.text] },
    ])
  })

  it('refuses from the first held word when they begin the text', async () => {
    const { socket, state } = await welcomed()
    socket.push('held', { items: [{ id: '~1', user: 'Ana', own_window: true, after: null, char_range: BROWN.text }] })
    expect(locksOf(state)).toEqual([{ user: 'Ana', own: true, char_ranges: [BROWN.text] }])
  })

  it('counts only text in a lock, and no lock that holds no text', async () => {
    const { state } = await welcomed({ ...WELCOME, presence: [{ user: 'Ben', regions: [{ style: 's1' }], locked: true }] })
    expect(locksOf(state)).toEqual([])
  })

  it('ignores the ephemeral events that are not about where people are', async () => {
    const { socket, state } = await welcomed({ ...WELCOME, people: [BEN] })
    socket.push('ephemeral', { sender: 'Ben', kind: 'typing', data: { on: true } })
    expect(state.presence).toEqual({})
  })

  it('replaces everything with what a new welcome says', async () => {
    const first = await welcomed({ ...WELCOME, people: [BEN], presence: [{ user: 'Ben', regions: [QUICK], locked: true }] })
    const again = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => again })
    const answer = window.connect()
    again.open()
    again.answer(1, WELCOME)
    first.socket.push('previews', { items: [{ id: 'p', user: 'Ben', own_window: false, after: null, char_range: null, text: 'x', caret: 1 }] })
    first.socket.push('held', { items: [{ id: '~1', user: 'Ana', own_window: true, after: null, char_range: BROWN.text }] })
    first.socket.push('people', { items: [{ id: '2', user: 'Ana', own_window: true, caret: null, selection: BROWN.text }] })
    first.people.welcome(await answer, window)
    expect(first.state).toEqual(emptyPeople())
  })

  it('tells the device where this window is', async () => {
    const { socket, people } = await welcomed()
    const shown = people.show([BROWN])
    expect(socket.last('presence')).toEqual({ id: 2, method: 'presence', params: { regions: [BROWN] } })
    socket.answer(2, {})
    await flush()
    await shown
  })
})
