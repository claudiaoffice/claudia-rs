import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { emptyPendingSteps, PendingSteps, type PendingStepsState } from '~/lib/protocol-4/pending-steps'
import { NOTE_MS } from '~/lib/protocol-4/text-note'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { ManualTime } from './manual-time'

async function welcomed(state: PendingStepsState = reactive(emptyPendingSteps()), time = new ManualTime()) {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  const answer = window.connect()
  socket.open()
  socket.answer(1, WELCOME)
  new PendingSteps(state, { sleep: time.sleep }).welcome(await answer, window)
  return { socket, state, time }
}

describe('the notes on steps that wait behind someone\'s words (D3134)', () => {
  it('[must not break: E18.3] tells the author while a step waits, then for a few seconds that it went in', async () => {
    const { socket, state, time } = await welcomed()
    socket.push('waiting', { step: 'a3-30', region: null, held_by: 'Ben' })
    expect(state.stepNotes).toEqual([{ kind: 'waiting', step: 'a3-30', user: 'Ben' }])
    await time.pass(NOTE_MS)
    expect(state.stepNotes).toHaveLength(1) // it stays for as long as the step waits
    socket.push('released', { step: 'a3-30' })
    expect(state.stepNotes).toEqual([{ kind: 'released', step: 'a3-30', user: 'Ben' }])
    await time.pass(NOTE_MS)
    expect(state.stepNotes).toEqual([])
  })

  it('tells the one whose words won for a few seconds that the other\'s waited for them', async () => {
    const { socket, state, time } = await welcomed()
    socket.push('other_waited', { step: 'b7-12', user: null })
    expect(state.stepNotes).toEqual([{ kind: 'other_waited', step: 'b7-12', user: null }])
    await time.pass(NOTE_MS)
    expect(state.stepNotes).toEqual([])
  })

  it('takes a release of a step it never heard wait as a note with no one named', async () => {
    const { socket, state } = await welcomed()
    socket.push('released', { step: 'a3-31' })
    expect(state.stepNotes).toEqual([{ kind: 'released', step: 'a3-31', user: null }])
  })

  it('forgets the notes with a new welcome, as a release may have come while away', async () => {
    const first = await welcomed()
    first.socket.push('waiting', { step: 'a3-30', region: null, held_by: 'Ben' })
    await welcomed(first.state)
    expect(first.state.stepNotes).toEqual([])
  })

  it('[must not break: E18.3] marks the words of a step that waits, as the named before it gave them, until it is released', async () => {
    const { socket, state } = await welcomed()
    socket.push('named', { series: '~3', ids: [{ from: 1, to: ['a3', 30], count: 4 }, { from: 6, to: ['a3', 40], count: 2 }] })
    socket.push('waiting', { step: 'a3-30', region: null, held_by: 'Ben' })
    expect(state.pendingWords).toEqual([
      { step: 'a3-30', user: 'Ben', char_range: { from: ['a3', 30], to: ['a3', 33] } },
      { step: 'a3-30', user: 'Ben', char_range: { from: ['a3', 40], to: ['a3', 41] } },
    ])
    socket.push('released', { step: 'a3-30' })
    expect(state.pendingWords).toEqual([])
  })

  it('marks no words for a step whose named came before other text, as they may not be its own', async () => {
    const { socket, state } = await welcomed()
    socket.push('named', { series: '~3', ids: [{ from: 1, to: ['a3', 30], count: 4 }] })
    socket.push('text', { operations: [] })
    socket.push('waiting', { step: 'a3-34', region: null, held_by: 'Ben' })
    expect(state.pendingWords).toEqual([])
    expect(state.stepNotes).toHaveLength(1)
  })

  it('forgets the marked words with a new welcome', async () => {
    const first = await welcomed()
    first.socket.push('named', { series: '~3', ids: [{ from: 1, to: ['a3', 30], count: 1 }] })
    first.socket.push('waiting', { step: 'a3-30', region: null, held_by: null })
    await welcomed(first.state)
    expect(first.state.pendingWords).toEqual([])
  })
})
