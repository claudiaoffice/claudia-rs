import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { closeWords, DeviceLink, type DeviceLinkState } from '~/lib/protocol-4/device-link'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { Welcome } from '~/lib/protocol-4.generated'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { ManualTime, flush } from './manual-time'

/** A window's link to a scripted device: each attempt gets a socket of its own, which the test drives. */
function device() {
  const sockets: ScriptedSocket[] = []
  const welcomes: Welcome[] = []
  const time = new ManualTime()
  const state: DeviceLinkState = reactive({ status: 'connecting', error: '', fileLost: null })
  const link = new DeviceLink(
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
    expect(d.state).toEqual({ status: 'open', error: '', fileLost: null })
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
    expect(d.state).toEqual({ status: 'closed', error: 'There is no such document.', fileLost: null })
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
    // each attempt gives its socket 5 s to open, and once it opened as long to be welcomed; between them the waits
    expect(d.time.asked).toEqual([5000, 5000, 250, 5000, 500, 5000, 1000, 5000, 5000])
    expect(d.state).toEqual({ status: 'open', error: '', fileLost: null })
    expect(d.welcomes).toHaveLength(2)
  })

  it('gives up an attempt that is not welcomed within 5 seconds, time enough to check a password, and tries again', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.open() // the hello is not answered: the device is still recovering
    await flush()
    await d.time.pass(5000)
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
    for (const code of [4400, 4401, 4403, 4404, 4408, 4426, 4513, 4514, 1013]) {
      const d = device()
      const opening = d.link.open()
      await d.welcome()
      await opening
      d.sockets[0]!.drop(code)
      expect(d.state).toMatchObject({ status: 'closed', error: closeWords(code) })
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
    expect(d.state).toEqual({ status: 'closed', error: 'There is no such document.', fileLost: 'gone' })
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
    expect(d.state).toEqual({ status: 'closed', error: closeWords(4404), fileLost: 'gone' })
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

  it('tries again after a hello refused with restarted or closed, while connecting again', async () => {
    for (const code of ['restarted', 'closed']) {
      const d = device()
      const opening = d.link.open()
      await d.welcome()
      await opening
      d.sockets[0]!.drop(1006)
      await d.time.pass(250)
      d.sockets[1]!.open()
      d.sockets[1]!.refuse(1, code, 'not yet')
      await flush()
      expect(d.state.status).toBe('reconnecting')
      await d.time.pass(500)
      await d.welcome()
      expect(d.state.status).toBe('open')
    }
  })

  it('ends at a hello refused with held: the document stays closed until the device restarts', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.open()
    d.sockets[1]!.refuse(1, 'held', 'This document cannot be opened right now.')
    await flush()
    expect(d.state).toEqual({ status: 'closed', error: 'This document cannot be opened right now.', fileLost: null })
  })

  it('connects again after a 1000 it did not ask for, and after 1011 (a window that fell behind)', async () => {
    for (const code of [1000, 1011, 1001, 4512]) {
      const d = device()
      const opening = d.link.open()
      await d.welcome()
      await opening
      d.sockets[0]!.drop(code)
      expect(d.state.status).toBe('reconnecting')
      await d.time.pass(250)
      await d.welcome()
      expect(d.state.status).toBe('open')
    }
  })

  it('moves on from an attempt on a device that is stuck and never reports the close', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.silentClose = true
    d.sockets[1]!.open()
    await flush()
    await d.time.pass(5000)
    expect(d.sockets[1]!.closedWith).toBe(1000)
    await d.time.pass(500)
    await d.welcome()
    expect(d.state.status).toBe('open')
  })

  it('gives a socket that is slow to open the time it needs: the time for the welcome starts when the hello goes', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    await d.time.pass(1000) // a background tab under load: the socket has not opened yet
    expect(d.sockets[1]!.closedWith).toBeUndefined()
    await d.welcome() // it opens, and the device welcomes at once
    expect(d.state.status).toBe('open')
    expect(d.sockets).toHaveLength(2)
  })

  it('gives up a socket that never opens, after a longer while, and tries again', async () => {
    const d = device()
    const opening = d.link.open()
    await d.welcome()
    await opening
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.silentClose = true // a device that took the connection but hangs before its upgrade
    await d.time.pass(5000)
    expect(d.sockets[1]!.closedWith).toBe(1000)
    await d.time.pass(500)
    await d.welcome()
    expect(d.state.status).toBe('open')
  })
})
