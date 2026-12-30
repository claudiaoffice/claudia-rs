import { describe, expect, it } from 'vitest'
import { locksOf } from '~/lib/protocol-4/people'
import { openOnDevice, type DeviceOpening } from '~/lib/protocol-4/opening'
import type { DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'
import type { WindowFeature } from '~/lib/protocol-4/device-document-session'
import type { Welcome } from '~/lib/protocol-4.generated'
import { WELCOME, ScriptedSocket } from './scripted-device'
import { ManualTime, flush } from './manual-time'

const BEN = { id: 7, user: 'Ben', color: '#3cb44b' }
const QUICK = { text: { from: ['b7', 1] as [string, number], to: ['b7', 5] as [string, number] } }

/** A device whose sockets the test drives, and the window's opening on it. */
function device(features: WindowFeature[] = []) {
  const sockets: ScriptedSocket[] = []
  const urls: string[] = []
  const time = new ManualTime()
  const opening: DeviceOpening = {
    doc: 'typed',
    name: 'Thesis',
    url: (doc) => `ws://device/api/docs/${doc}/ws`,
    user: 'Ana',
    password: '',
    create: true,
    locale: 'en',
    socket: (url) => {
      urls.push(url)
      const socket = new ScriptedSocket()
      sockets.push(socket)
      return socket
    },
  }
  const open = async (welcome: Welcome = WELCOME): Promise<DeviceComposesSession> => {
    const opened = openOnDevice(opening, { sleep: time.sleep, features })
    sockets.at(-1)!.open()
    sockets.at(-1)!.answer(1, welcome)
    return opened
  }
  return { sockets, urls, time, opening, open }
}

describe('a composes window on a claudia device', () => {
  it('[must not break: E18.2] connects, takes the welcome, and shows who is here and what they lock', async () => {
    const d = device()
    const session = await d.open({ ...WELCOME, people: [BEN], presence: [{ user: 'Ben', regions: [QUICK], locked: true }], created: true })
    expect(d.sockets[0]!.sent[0]).toEqual({ id: 1, method: 'hello', params: { protocol: 4, user: 'Ana', password: '', create: true, name: 'Thesis', locale: 'en' } })
    expect(session.device).toMatchObject({ status: 'open', doc: WELCOME.doc, name: 'Letter', me: { id: 1, user: 'Ana', role: 'owner', color: '#e6194b' }, created: true })
    expect(locksOf(session.device)).toEqual([{ user: 'Ben', own: false, char_ranges: [QUICK.text] }])
  })

  it('names the file a new document is made of in the hello that creates it, and never again', async () => {
    const d = device()
    d.opening.import = 'token'
    await d.open()
    expect(d.sockets[0]!.sent[0]).toMatchObject({ method: 'hello', params: { create: true, import: 'token' } })
    d.sockets[0]!.drop(1006)
    await d.time.pass(250)
    d.sockets[1]!.open()
    expect(JSON.stringify(d.sockets[1]!.sent[0])).not.toContain('token')
  })

  it('throws a refusal of the protocol, or a close with 4426, as any other: nothing falls back to protocol 3', async () => {
    const closed = device()
    const opening = openOnDevice(closed.opening)
    closed.sockets[0]!.open()
    closed.sockets[0]!.drop(4426)
    await expect(opening).rejects.toMatchObject({ code: 'closed', closeCode: 4426 })
    const refused = device()
    const answer = openOnDevice(refused.opening)
    refused.sockets[0]!.open()
    refused.sockets[0]!.refuse(1, 'unsupported_protocol', 'protocol 4 only')
    await expect(answer).rejects.toMatchObject({ code: 'unsupported_protocol' })
    expect(closed.sockets).toHaveLength(1)
    expect(refused.sockets).toHaveLength(1)
  })

  it('gives the Share window the users the device names, and says so when it names none', async () => {
    const d = device()
    const session = await d.open()
    const asked = session.account.roster()
    const socket = d.sockets[0]!
    const request = socket.sent.at(-1) as { id: number; method: string }
    expect(request.method).toBe('roster')
    socket.answer(request.id, [{ user: 'Ana', role: 'owner' }])
    expect(await asked).toEqual([{ user: 'Ana', role: 'owner' }])
    const refused = session.account.roster()
    socket.refuse((socket.sent.at(-1) as { id: number }).id, 'restarted', 'the document closed')
    expect(await refused).toBe(false)
    expect(session.state.notice?.text).toBe('the document closed')
  })

  it('throws any other refusal of the hello', async () => {
    const d = device()
    const opening = openOnDevice(d.opening)
    d.sockets[0]!.open()
    d.sockets[0]!.refuse(1, 'not_found', 'There is no such document.')
    await expect(opening).rejects.toMatchObject({ code: 'not_found' })
    expect(d.sockets[0]!.closedWith).toBe(1000)
  })

  it('[must not break: E18.13] asks again for a document whose file is settling, and opens it', async () => {
    const d = device()
    const opened = openOnDevice({ ...d.opening, create: false }, { sleep: d.time.sleep })
    d.sockets[0]!.open()
    d.sockets[0]!.refuse(1, 'restarted', 'it opens again in a moment')
    await flush()
    expect(d.sockets[0]!.closedWith).toBe(1000)
    await d.time.pass(250)
    d.sockets[1]!.open()
    d.sockets[1]!.answer(1, WELCOME)
    expect((await opened).device.status).toBe('open')
    expect(d.sockets).toHaveLength(2)
  })

  it('gives up on a document that does not settle, and never asks twice to create one', async () => {
    const d = device()
    const opening = openOnDevice({ ...d.opening, create: false }, { sleep: () => Promise.resolve() })
    const refused = expect(opening).rejects.toMatchObject({ code: 'restarted' })
    for (let i = 0; i < 17; i++) {
      d.sockets[i]!.open()
      d.sockets[i]!.refuse(1, 'restarted', 'it opens again in a moment')
      await flush()
    }
    await refused
    expect(d.sockets).toHaveLength(17)
    const creating = device()
    const answer = openOnDevice(creating.opening, { sleep: () => Promise.resolve() })
    creating.sockets[0]!.open()
    creating.sockets[0]!.refuse(1, 'restarted', 'try again')
    await expect(answer).rejects.toMatchObject({ code: 'restarted' })
    expect(creating.sockets).toHaveLength(1)
  })

  it.each(['bad_request', 'not_found'] as const)('says in its own words that no document has the name typed (%s)', async (code) => {
    const d = device()
    const answer = openOnDevice({ ...d.opening, create: false, doc: 'Thesis' })
    d.sockets[0]!.open()
    d.sockets[0]!.refuse(1, code, "not a document's id")
    await expect(answer).rejects.toMatchObject({ code, message: 'There is no document “Thesis” here.' })
  })

  it('refuses a name of more than 200 characters before it asks the device', async () => {
    const long = 'é'.repeat(201)
    for (const names of [{ name: long }, { user: long }]) {
      const d = device()
      await expect(openOnDevice({ ...d.opening, ...names })).rejects.toMatchObject({ message: 'A name has at most 200 characters.' })
      expect(d.sockets).toHaveLength(0)
    }
  })

  it('refuses a device document of another app, and closes its socket', async () => {
    const d = device()
    await expect(d.open({ ...WELCOME, app: 'computes' })).rejects.toMatchObject({ code: 'not_in_this_build' })
    expect(d.sockets[0]!.closedWith).toBe(1000)
  })

  it('[must not break: E18.2] connects again by itself, without making the document again, and shows what the device says now', async () => {
    const d = device()
    const session = await d.open({ ...WELCOME, people: [BEN], created: true })
    d.sockets[0]!.drop(1006)
    expect(session.device.status).toBe('reconnecting')
    expect(() => session.needOpenSocket()).toThrow()
    await d.time.pass(250)
    d.sockets[1]!.open()
    d.sockets[1]!.answer(1, WELCOME)
    await flush()
    expect(d.sockets[1]!.sent[0]!.params).not.toHaveProperty('create')
    expect(d.urls).toEqual(['ws://device/api/docs/typed/ws', `ws://device/api/docs/${WELCOME.doc}/ws`]) // the one created
    expect(session.device).toMatchObject({ status: 'open', people: [], created: true })
    expect(session.needOpenSocket()).toBeDefined()
    d.sockets[0]!.push('joined', BEN) // the old socket, after the new welcome
    expect(session.device.people).toEqual([])
  })

  it('gives each welcome and its socket to the features it was given', async () => {
    const heard: Welcome[] = []
    const d = device([{ welcome: (welcome) => heard.push(welcome) }])
    await d.open()
    expect(heard).toEqual([WELCOME])
  })

  it('keeps the notes on steps that wait, and lets them go in its own time', async () => {
    const d = device()
    const session = await d.open()
    d.sockets[0]!.push('other_waited', { step: 'b7-12', user: 'Ben' })
    expect(session.device.stepNotes).toEqual([{ kind: 'other_waited', step: 'b7-12', user: 'Ben' }])
    await d.time.pass(4000)
    expect(session.device.stepNotes).toEqual([])
  })

  it('tells the device the App Language when the welcome speaks another', async () => {
    const d = device()
    const session = await d.open({ ...WELCOME, locale: 'de' })
    expect(d.sockets[0]!.last('set_locale')).toMatchObject({ params: { locale: 'en' } })
    d.sockets[0]!.refuse(2, 'unknown_method', 'no')
    await flush()
    expect(session.device.status).toBe('open')
  })

  it('tells the others where the window is, and is closed for good when closed', async () => {
    const d = device()
    const session = await d.open()
    const shown = session.show([QUICK])
    expect(d.sockets[0]!.last('presence')).toMatchObject({ params: { regions: [QUICK] } })
    session.close()
    await expect(shown).rejects.toMatchObject({ code: 'closed' })
    await session.settled()
    expect(session.device.status).toBe('closed')
  })
})
