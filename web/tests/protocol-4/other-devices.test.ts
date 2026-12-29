import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import { emptyOtherDevices, OtherDevices, showsNotConnected, type OtherDevicesState } from '~/lib/protocol-4/other-devices'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { Branch, Welcome } from '~/lib/protocol-4.generated'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'

const BENS: Branch = { id: 'b7-12', kind: 'offline', label: 'Ben', active: false, forked_from: 'a3-40', head: 'b7-12' }

async function welcomed(state: OtherDevicesState = reactive(emptyOtherDevices()), told: Partial<Welcome> = {}) {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  const answer = window.connect()
  socket.open()
  socket.answer(1, { ...WELCOME, ...told })
  const devices = new OtherDevices(state)
  devices.welcome(await answer, window)
  return { socket, state, devices }
}

describe('the other devices, from protocol 4', () => {
  it('[must not break: E18.2] notes that Ben also wrote while apart, from his branch', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: BENS })
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben', own: false, together: false }])
  })

  it('notes each branch once, and not the window\'s own line, a restore or a removal', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: BENS })
    socket.push('offline_branch', { branch: BENS })
    socket.push('offline_branch', { branch: { ...BENS, id: 'a3-41', label: 'Ana', active: true } })
    socket.push('offline_branch', { branch: { ...BENS, id: 'r1', kind: 'restore' } })
    socket.push('offline_branch', { branch: { ...BENS, id: 'r2', kind: 'removal' } })
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben', own: false, together: false }])
  })

  it('names the note once the device tells it again with the name, as when the other\'s presence comes', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: { ...BENS, label: 'another device' } })
    socket.push('offline_branch', { branch: BENS })
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben', own: false, together: false }])
  })

  it('knows what this person wrote on another device of theirs, also once a note without a name gets one', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: { ...BENS, id: 'a9-3', label: 'another device' } })
    expect(state.alsoWrote).toEqual([{ branch: 'a9-3', name: 'another device', own: false, together: false }])
    socket.push('offline_branch', { branch: { ...BENS, id: 'a9-3', label: WELCOME.user } })
    expect(state.alsoWrote).toEqual([{ branch: 'a9-3', name: WELCOME.user, own: true, together: false }])
  })

  it('notes work someone did on main, by main\'s own id, but not the window\'s main', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: { ...BENS, id: '5eed-1', kind: 'main', label: 'Ana' } })
    socket.push('offline_branch', { branch: { ...BENS, id: 'main', kind: 'main', label: 'main' } })
    expect(state.alsoWrote).toEqual([{ branch: '5eed-1', name: 'Ana', own: true, together: false }])
  })

  it('notes that both texts came together on main', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: { ...BENS, id: '5eed-1', kind: 'main', together: true } })
    expect(state.alsoWrote).toEqual([{ branch: '5eed-1', name: 'Ben', own: false, together: true }])
  })

  it('[must not break: E18.9] asks the device for its branches after the welcome, so that a reload keeps the note', async () => {
    const { socket, state } = await welcomed()
    const asked = socket.last('branches')
    expect(asked?.params).toEqual({})
    const main: Branch = { id: 'main', kind: 'main', label: 'main', active: false, forked_from: null, head: null }
    const anas: Branch = { id: 'a3-41', kind: 'offline', label: 'Ana', active: true, forked_from: null, head: null }
    socket.answer(asked!.id, [main, anas, BENS])
    await Promise.resolve()
    await Promise.resolve()
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben', own: false, together: false }])
  })

  it('keeps the notes it has when the device refuses branches', async () => {
    const { socket, state } = await welcomed()
    socket.push('offline_branch', { branch: BENS })
    socket.refuse(socket.last('branches')!.id, 'not_in_this_build', 'branches is not in this build')
    await Promise.resolve()
    expect(state.alsoWrote).toEqual([{ branch: 'b7-12', name: 'Ben', own: false, together: false }])
  })

  it('keeps the note when the window connects to its device again', async () => {
    const first = await welcomed()
    first.socket.push('offline_branch', { branch: BENS })
    await welcomed(first.state)
    expect(first.state.alsoWrote).toHaveLength(1)
  })

  it('[must not break: E18.2] shows the bar while the device is apart, from the welcome and the connected event', async () => {
    const { socket, state } = await welcomed(reactive(emptyOtherDevices()), { connected: false, apart: true })
    expect(showsNotConnected(state)).toBe(true)
    socket.push('connected', { connected: true, apart: false })
    expect(state).toMatchObject({ connected: true, apart: false })
    expect(showsNotConnected(state)).toBe(false)
  })

  it('shows no bar on a device that never met another', async () => {
    const { state } = await welcomed()
    expect(state).toMatchObject({ connected: false, apart: false })
    expect(showsNotConnected(state)).toBe(false)
  })
})
