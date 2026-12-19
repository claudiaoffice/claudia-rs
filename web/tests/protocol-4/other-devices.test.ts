import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { emptyOtherDevices, OtherDevices, showsNotConnected, type OtherDevicesState } from '~/lib/protocol-4/other-devices'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { Branch } from '~/lib/protocol-4.generated'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'

const BENS: Branch = { id: 'b7-12', kind: 'offline', label: 'Ben', active: false, forked_from: 'a3-40', head: 'b7-12' }

async function welcomed(state: OtherDevicesState = reactive(emptyOtherDevices())) {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  const answer = window.connect()
  socket.open()
  socket.answer(1, WELCOME)
  const devices = new OtherDevices(state)
  devices.welcome(await answer, window)
  return { socket, state, devices }
}

describe('the other devices, from protocol 4', () => {
  it('[must not break: E18.2] notes that Ben also wrote while apart, from his branch', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: BENS })
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben' }])
  })

  it('notes each branch once, and not the window\'s own line, a restore or a removal', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: BENS })
    socket.push('offline_branch', { branch: BENS })
    socket.push('offline_branch', { branch: { ...BENS, id: 'a3-41', label: 'Ana', active: true } })
    socket.push('offline_branch', { branch: { ...BENS, id: 'r1', kind: 'restore' } })
    socket.push('offline_branch', { branch: { ...BENS, id: 'r2', kind: 'removal' } })
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben' }])
  })

  it('keeps the note when the window connects to its device again', async () => {
    const first = await welcomed()
    first.socket.push('offline_branch', { branch: BENS })
    await welcomed(first.state)
    expect(first.state.alsoWrote).toHaveLength(1)
  })

  it('shows the bar only once the device says it is not connected', () => {
    expect(showsNotConnected({ connected: null, alsoWrote: [] })).toBe(false)
    expect(showsNotConnected({ connected: true, alsoWrote: [] })).toBe(false)
    expect(showsNotConnected({ connected: false, alsoWrote: [] })).toBe(true)
  })
})
