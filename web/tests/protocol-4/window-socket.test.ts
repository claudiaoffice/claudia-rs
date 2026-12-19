import { describe, expect, it } from 'vitest'
import { Refused } from '~/lib/protocol-4/framing'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'

function opened() {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  return { socket, window }
}

describe('the window socket on protocol 4', () => {
  it('says hello first, with protocol 4, and gives back the welcome', async () => {
    const { socket, window } = opened()
    const welcome = window.connect()
    socket.open()
    expect(socket.sent[0]).toEqual({ id: 1, method: 'hello', params: HELLO })
    socket.answer(1, WELCOME)
    expect(await welcome).toEqual(WELCOME)
  })

  it('refuses a hello with the code and message the device gave', async () => {
    const { socket, window } = opened()
    const welcome = window.connect()
    socket.open()
    socket.refuse(1, 'not_found', 'no such document')
    await expect(welcome).rejects.toEqual(new Refused('not_found', 'no such document'))
  })

  it('fails a hello whose window socket closes before the welcome, with the close code', async () => {
    const { socket, window } = opened()
    const welcome = window.connect()
    socket.open()
    socket.drop(4426)
    await expect(welcome).rejects.toMatchObject({ code: 'closed', closeCode: 4426 })
  })

  it('answers a request with what the device answered to its id', async () => {
    const { socket, window } = opened()
    void window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    const ping = window.request('ping', {})
    expect(socket.sent[1]).toEqual({ id: 2, method: 'ping', params: {} })
    socket.answer(2, { version: 'v2', branch: 'main' })
    expect(await ping).toEqual({ version: 'v2', branch: 'main' })
  })

  it('refuses a request when the device refuses it, and every waiting one when the window socket closes', async () => {
    const { socket, window } = opened()
    void window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    const refused = window.request('presence', { regions: [] })
    const waiting = window.request('ping', {})
    socket.refuse(2, 'bad_request', 'no')
    await expect(refused).rejects.toMatchObject({ code: 'bad_request' })
    socket.drop(1006)
    await expect(waiting).rejects.toMatchObject({ code: 'closed', closeCode: 1006 })
    await expect(window.request('ping', {})).rejects.toMatchObject({ code: 'closed' })
  })

  it('hands each event to the listeners of its name, with its data', () => {
    const { socket, window } = opened()
    const joined: unknown[] = []
    const left: unknown[] = []
    window.on('joined', (person) => joined.push(person))
    window.on('left', (gone) => left.push(gone))
    void window.connect()
    socket.open()
    socket.push('joined', { id: 4, user: 'Ben', color: '#3cb44b' })
    expect(joined).toEqual([{ id: 4, user: 'Ben', color: '#3cb44b' }])
    expect(left).toEqual([])
  })

  it('drops a frame that is not JSON, an event it does not know and an answer nobody waits for', () => {
    const { socket, window } = opened()
    const heard: unknown[] = []
    window.on('joined', (person) => heard.push(person))
    void window.connect()
    socket.open()
    socket.onmessage?.({ data: 'not json' })
    socket.onmessage?.({ data: JSON.stringify({ event: 'joined' }) })
    socket.onmessage?.({ data: JSON.stringify({ event: 'from_a_newer_device', data: {} }) })
    socket.answer(99, {})
    expect(heard).toEqual([])
  })

  it('gives an attempt up at once, even on a device that never reports the close', async () => {
    const { socket, window } = opened()
    socket.silentClose = true
    const closes: number[] = []
    window.onClose((code) => closes.push(code))
    const welcome = window.connect()
    socket.open()
    window.abandon()
    await expect(welcome).rejects.toMatchObject({ code: 'closed', closeCode: null })
    expect(socket.closedWith).toBe(1000)
    expect(socket.onmessage).toBeNull()
    expect(closes).toEqual([])
    await expect(window.request('ping', {})).rejects.toMatchObject({ code: 'closed' })
  })

  it('refuses the requests waiting on a socket it gives up, and gives up one never opened', async () => {
    const { socket, window } = opened()
    const welcomed = window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    await welcomed
    const waiting = window.request('ping', {})
    window.abandon()
    await expect(waiting).rejects.toMatchObject({ code: 'closed', closeCode: null })
    const never = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO })
    expect(() => never.abandon()).not.toThrow()
  })

  it('takes no frame more once its socket closed: an old socket\'s late events count for nothing', () => {
    const { socket, window } = opened()
    const joined: unknown[] = []
    window.on('joined', (person) => joined.push(person))
    void window.connect().catch(() => {})
    socket.open()
    socket.answer(1, WELCOME)
    socket.drop(1006)
    socket.push('joined', { id: 4, user: 'Ben', color: '#3cb44b' })
    socket.drop(1006) // a second close report is not told again
    expect(joined).toEqual([])
  })

  it('tells its close listeners the code, and whether the window asked for the close', () => {
    const lost = opened()
    const closes: [number, boolean][] = []
    lost.window.onClose((code, requested) => closes.push([code, requested]))
    void lost.window.connect().catch(() => {})
    lost.socket.open()
    lost.socket.drop(1006)
    const asked = opened()
    asked.window.onClose((code, requested) => closes.push([code, requested]))
    void asked.window.connect().catch(() => {})
    asked.socket.open()
    asked.window.close()
    expect(closes).toEqual([
      [1006, false],
      [1000, true],
    ])
  })
})
