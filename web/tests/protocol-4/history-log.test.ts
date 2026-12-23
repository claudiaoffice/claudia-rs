import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { emptyHistoryLog, HistoryLog, type HistoryLogState } from '~/lib/protocol-4/history-log'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { CommandEvent, LogEntry } from '~/lib/protocol-4.generated'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { flush } from './manual-time'

const entry = (step: string, author: string | null = 'Ana'): LogEntry => ({
  step,
  author,
  origin: 'do',
  time: '2026-12-23T14:03:12Z',
  description: { kind: 'typed', words: { text: step, cut: false } },
  of: null,
  redacted: false,
})

const command = (step: string): CommandEvent => ({
  step,
  version: 'v2',
  author: 'Ana',
  origin: 'do',
  time: '2026-12-23T14:03:12Z',
  description: { kind: 'typed', words: { text: step, cut: false } },
})

const steps = (state: HistoryLogState) => state.historyLines.map((line) => line.step)

/** A window's history, and a way to welcome it on one more socket. */
function history() {
  const state = reactive(emptyHistoryLog())
  const log = new HistoryLog(state)
  const welcome = async () => {
    const socket = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
    const answer = window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    log.welcome(await answer, window)
    return socket
  }
  return { state, welcome }
}

describe('the lines of the history, from protocol 4', () => {
  it('[must not break: E18.2] shows the lines the device has, then each step it tells of', async () => {
    const { state, welcome } = history()
    const socket = await welcome()
    expect(socket.last('log')?.params).toEqual({ limit: 5000 })
    socket.answer(socket.last('log')!.id, [entry('a-1'), entry('a-2')])
    await flush()
    socket.push('command', command('a-3'))
    expect(steps(state)).toEqual(['a-1', 'a-2', 'a-3'])
    expect(state.historyLines[2]).toEqual({ step: 'a-3', author: 'Ana', origin: 'do', time: '2026-12-23T14:03:12Z', description: command('a-3').description })
  })

  it('shows a step once that was told of while the lines were asked for, whether they have it or not', async () => {
    const { state, welcome } = history()
    const socket = await welcome()
    socket.push('command', command('a-2'))
    socket.push('command', command('a-3'))
    socket.answer(socket.last('log')!.id, [entry('a-1'), entry('a-2')])
    await flush()
    expect(steps(state)).toEqual(['a-1', 'a-2', 'a-3'])
    socket.push('command', command('a-3'))
    expect(steps(state)).toEqual(['a-1', 'a-2', 'a-3'])
  })

  it('keeps the lines while it connects again, and an answer from the old socket changes nothing', async () => {
    const { state, welcome } = history()
    const first = await welcome()
    first.answer(first.last('log')!.id, [entry('a-1')])
    await flush()
    first.push('joined', { id: 7, user: 'Ben', color: '#3cb44b' }) // every line has its name: nothing to ask
    expect(first.sent.filter((frame) => frame.method === 'log')).toHaveLength(1)
    const second = await welcome()
    expect(steps(state)).toEqual(['a-1'])
    second.answer(second.last('log')!.id, [entry('a-1'), entry('a-2')])
    await flush()
    expect(steps(state)).toEqual(['a-1', 'a-2'])
  })

  it('asks again for the names once someone joins, and the newest answer counts', async () => {
    const { state, welcome } = history()
    const socket = await welcome()
    const asked = socket.last('log')!.id
    socket.answer(asked, [entry('b-1', null)])
    await flush()
    expect(state.historyLines[0]!.author).toBeNull()
    socket.push('joined', { id: 7, user: 'Ben', color: '#3cb44b' })
    const second = socket.last('log')!.id
    socket.push('joined', { id: 8, user: 'Carl', color: '#3cb44b' })
    const third = socket.last('log')!.id
    expect(new Set([asked, second, third]).size).toBe(3)
    socket.answer(third, [entry('b-1', 'Ben')])
    socket.answer(second, [entry('b-1', null)])
    await flush()
    expect(state.historyLines.map((line) => line.author)).toEqual(['Ben'])
  })

  it('keeps a name it showed when the device, asked again, no longer knows it', async () => {
    const { state, welcome } = history()
    const first = await welcome()
    first.answer(first.last('log')!.id, [entry('b-1', 'Ben'), entry('c-1', null)])
    await flush()
    const second = await welcome()
    second.answer(second.last('log')!.id, [entry('b-1', null), entry('c-1', null), entry('a-1')])
    await flush()
    expect(state.historyLines.map((line) => line.author)).toEqual(['Ben', null, 'Ana'])
  })

  it('keeps the lines it has when the device refuses to give them', async () => {
    const { state, welcome } = history()
    const socket = await welcome()
    socket.push('command', command('a-1'))
    socket.refuse(socket.last('log')!.id, 'restarted', 'connect again')
    await flush()
    socket.push('command', command('a-2'))
    expect(steps(state)).toEqual(['a-1', 'a-2'])
  })

  it('has no line for a step a viewer is told of without what it did', async () => {
    const { state, welcome } = history()
    const socket = await welcome()
    socket.push('command', { step: 'a-1', version: 'v2' })
    expect(steps(state)).toEqual([])
  })
})
