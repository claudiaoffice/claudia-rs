import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { Reconnecting, type WindowLinkState } from '~/lib/protocol-4/reconnecting'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { Welcome } from '~/lib/protocol-4.generated'
import { closeMessage } from '~/lib/protocol'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { ManualTime, flush } from './manual-time'

/** A window's link to a scripted device: each attempt gets a socket of its own, which the test drives. */
function device() {
  const sockets: ScriptedSocket[] = []
  const welcomes: Welcome[] = []
  const time = new ManualTime()
  const state: WindowLinkState = reactive({ status: 'connecting', error: '' })
  const link = new Reconnecting(
    state,
    () => {
      const socket = new ScriptedSocket()
      sockets.push(socket)
      return new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
    },
    (welcome) => {
      welcomes.push(welcome)
    },
    { sleep: time.sleep },
  )
  /** The latest socket opens and the device welcomes the window. */
  const welcome = async (w: Welcome = WELCOME) => {
    const socket = sockets.at(-1)!
    socket.open()
    socket.answer(1, w)
    await flush()
  }
  return { sockets, welcomes, time, state, link, welcome }
}

describe('reconnecting a window to its device', () => {
  it('is open once the device welcomed the window, and hands on the welcome', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    expect(d.state).toEqual({ status: 'open', error: '' })
    expect(d.welcomes).toEqual([WELCOME])
    expect(d.link.socket).not.toBeNull()
  })

  it('takes a socket the device already welcomed, without saying hello again', async () => {
    const d = device()
    const probe = new ScriptedSocket()
    const socket = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => probe })
    const welcomed = socket.connect()
    probe.open()
    probe.answer(1, WELCOME)
    await d.link.open({ socket, welcome: await welcomed })
    expect(d.sockets).toEqual([])
    expect(d.state.status).toBe('open')
    expect(d.welcomes).toEqual([WELCOME])
  })

  it('throws a refused hello and is closed, with the refusal in words', async () => {
    const d = device()
    const opening = d.link.open()
    d.sockets[0]!.open()
    d.sockets[0]!.refuse(1, 'not_found', 'There is no such document.')
    await expect(opening).rejects.toMatchObject({ code: 'not_found' })
    expect(d.state).toEqual({ status: 'closed', error: 'There is no such document.' })
  })

  it('[must not break: E18.2] connects again by itself when the device is gone and back, waiting 0.25 s, 0.5 s, then every second', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006) // the device was killed
    expect(d.state.status).toBe('reconnecting')
    await d.time.pass(250)
    d.sockets[1]!.drop(1006) // not started yet
    await flush()
    await d.time.pass(500)
    d.sockets[2]!.drop(1006)
    await flush()
    await d.time.pass(1000)
    await d.welcome() // started again
    // each attempt also gives itself a second to be welcomed
    expect(d.time.asked).toEqual([1000, 250, 1000, 500, 1000, 1000, 1000])
    expect(d.state).toEqual({ status: 'open', error: '' })
    expect(d.welcomes).toHaveLength(2)
  })

  it('gives up an attempt that is not welcomed within a second, and tries again', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.open() // the hello is not answered: the device is still recovering
    await d.time.pass(1000)
    expect(d.sockets[1]!.closedWith).toBe(1000)
    await d.time.pass(500)
    await d.welcome()
    expect(d.state.status).toBe('open')
  })

  it('starts counting the waits again after a welcome', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    await d.welcome()
    d.sockets[1]!.drop(4512)
    expect(d.time.asked.at(-1)).toBe(250)
  })

  it('stops at a close that will not change by itself, saying why', async () => {
    for (const code of [4400, 4401, 4403, 4404, 4408, 4426, 4513, 1013]) {
      const d = device()
      const opening = d.link.open()
      await d.welcome()
      await opening
      d.sockets[0]!.drop(code)
      expect(d.state).toEqual({ status: 'closed', error: closeMessage(code) })
    }
  })

  it('stops when a hello on the way back is refused for good', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1001)
    await d.time.pass(250)
    d.sockets[1]!.open()
    d.sockets[1]!.refuse(1, 'not_found', 'There is no such document.')
    await flush()
    expect(d.state).toEqual({ status: 'closed', error: 'There is no such document.' })
    expect(d.sockets[1]!.closedWith).toBe(1000) // the refused socket is not left open
  })

  it('stops when a socket on the way back is closed for good', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1001)
    await d.time.pass(250)
    d.sockets[1]!.drop(4404)
    await flush()
    expect(d.state).toEqual({ status: 'closed', error: closeMessage(4404) })
  })

  it('is closed, and does not come back, when the window closes it', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.link.close()
    expect(d.state.status).toBe('closed')
    expect(d.sockets[0]!.closedWith).toBe(1000)
    expect(d.link.socket).toBeNull()
  })

  it('stops trying when the window closes while it waits to try again', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    d.link.close()
    await d.time.pass(250)
    expect(d.sockets).toHaveLength(1)
    await d.link.settled()
    expect(d.state.status).toBe('closed')
  })
})
