// Inviting with a one-time code, over the window's own device (Taiga #1214): what the window asks, what it makes of the answers,
// and what it does once the person is out.
import { describe, expect, it } from 'vitest'
import { openOnDevice } from '~/lib/protocol-4/opening'
import { ScriptedSocket, WELCOME } from './scripted-device'
import { ManualTime, flush } from './manual-time'

/** A window welcomed with `welcome`, opened with `code` if there is one. */
async function opened(welcome: Partial<typeof WELCOME> = {}, code?: string) {
  const sockets: ScriptedSocket[] = []
  const time = new ManualTime()
  const socket = () => {
    sockets.push(new ScriptedSocket())
    return sockets.at(-1)!
  }
  const opening = openOnDevice({ doc: 'd', url: () => 'ws://device', user: 'Ben', password: 'Garden-2028', code, socket }, { sleep: time.sleep })
  sockets[0]!.open()
  sockets[0]!.answer(1, { ...WELCOME, ...welcome })
  const session = await opening
  await flush()
  return { session, sockets, time, device: sockets[0]! }
}

describe('the hello with a one-time code', () => {
  it('[must not break: E18.14] has the code once: connecting again is with the password alone', async () => {
    const { sockets, time } = await opened({}, 'K7QM-4PXR')
    expect(sockets[0]!.sent[0]!.params).toMatchObject({ user: 'Ben', password: 'Garden-2028', one_time_code: 'K7QM-4PXR' })
    sockets[0]!.drop(1006)
    await time.pass(250)
    sockets[1]!.open()
    expect(sockets[1]!.sent[0]!.params).toMatchObject({ user: 'Ben', password: 'Garden-2028' })
    expect(sockets[1]!.sent[0]!.params).not.toHaveProperty('one_time_code')
  })
})

describe('a document that is opened again as the code is taken', () => {
  /** The device takes the code, says that it opens the document again, and then answers `answer`: the window's sockets. */
  async function asksAgain() {
    const sockets: ScriptedSocket[] = []
    const socket = () => {
      sockets.push(new ScriptedSocket())
      return sockets.at(-1)!
    }
    const opening = openOnDevice({ doc: 'd', url: () => 'ws://device', user: 'Ben', password: 'Garden-2028', code: 'K7QM-4PXR', socket }, { sleep: () => Promise.resolve() })
    return { sockets, opening }
  }

  it('lets him in with his password when the code was taken already', async () => {
    const { sockets, opening } = await asksAgain()
    sockets[0]!.open()
    sockets[0]!.refuse(1, 'restarted', 'again in a moment')
    await flush()
    sockets[1]!.open()
    sockets[1]!.refuse(1, 'code_used', 'used')
    await flush()
    sockets[2]!.open()
    expect(sockets[2]!.sent[0]!.params).not.toHaveProperty('one_time_code')
    sockets[2]!.answer(1, WELCOME)
    await opening
  })

  it('says at once that a code is used when it was so before', async () => {
    const { sockets, opening } = await asksAgain()
    sockets[0]!.open()
    sockets[0]!.refuse(1, 'code_used', 'used')
    await expect(opening).rejects.toMatchObject({ code: 'code_used' })
    expect(sockets).toHaveLength(1)
  })
})

describe('inviting', () => {
  it('gives the code the device made', async () => {
    const { session, device } = await opened()
    const invited = session.invitations.invite('Ben', 'viewer')
    expect(device.last('add_user')!.params).toEqual({ user: 'Ben', role: 'viewer' })
    device.answer(device.last('add_user')!.id, { code: 'K7QM-4PXR' })
    expect(await invited).toEqual({ code: 'K7QM-4PXR' })
    const again = session.invitations.newCode('Ben')
    expect(device.last('new_code')!.params).toEqual({ user: 'Ben' })
    device.answer(device.last('new_code')!.id, { code: 'T3HW-9NVC' })
    expect(await again).toEqual({ code: 'T3HW-9NVC' })
  })

  it('says why there is none', async () => {
    const { session, device } = await opened()
    for (const [code, answer] of [
      ['name_taken', { taken: true }],
      ['bad_request', { refused: 'A name has at most 200 characters.' }],
      ['not_found', { refused: 'They have opened the document by now and need no new code.' }],
      ['not_saved', { refused: 'No code could be made. Try again.' }],
    ] as const) {
      const invited = session.invitations.invite('Ben', 'editor')
      device.refuse(device.last('add_user')!.id, code, 'no')
      expect(await invited).toEqual(answer)
    }
    device.drop(1006)
    expect(await session.invitations.invite('Ben', 'editor')).toEqual({ refused: 'No code could be made. Try again.' })
    expect(await session.invitations.list()).toBeNull()
  })

  it('knows when the list changed', async () => {
    const { session, device } = await opened()
    const before = session.state.peopleChanges!
    device.push('roster_changed', {})
    expect(session.state.peopleChanges).toBe(before + 1)
  })
})

describe('somebody who may not write', () => {
  it('[must not break: E18.14] is out: told why, and nothing more is typed', async () => {
    const { session, device } = await opened({ role: 'editor' })
    expect([session.state.out, session.readOnly]).toEqual([null, false])
    device.push('out', { why: 'code_used_twice' })
    expect([session.state.out, session.readOnly]).toEqual(['code_used_twice', true])
    session.type('x')
    expect(device.last('replace_text')).toBeUndefined()
    expect((await opened({ role: 'editor', out: 'code_replaced' })).session.state.out).toBe('code_replaced')
  })

  it('may only look: the window asks for no history', async () => {
    expect((await opened({ role: 'viewer' })).device.last('log')).toBeUndefined()
    const { device } = await opened({ role: 'editor' })
    const asked = device.last('log')!
    device.push('roster_changed', {})
    expect(device.last('log')!.id).toBeGreaterThan(asked.id)
  })
})
