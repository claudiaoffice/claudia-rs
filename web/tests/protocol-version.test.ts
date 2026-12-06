// D1961 (E3.2): the page knows the protocol version it was built for, from the server's own description. A welcome that
// names another one means the page and its server do not match (usually a page kept across an update of the server):
// the person is told once to reload it, and the page goes on working.
import { describe, expect, it } from 'vitest'
import { PROTOCOL } from '~/lib/protocol.generated'
import { closeMessage, ProtocolError } from '~/lib/protocol'
import { Session } from '~/lib/session'
import { FakeServer } from './support/fake-server'

async function opened(welcome: { protocol?: number }) {
  const server = new FakeServer('computes', { welcome })
  const session = new Session(() => server)
  await session.open()
  return session
}

describe('the protocol version of the welcome (D1961)', () => {
  it('says nothing when the server speaks the version the page was built for', async () => {
    const session = await opened({ protocol: PROTOCOL })
    expect(session.state.notice).toBeNull()
    expect(session.state.status).toBe('open')
  })

  it('asks the person to reload a page that does not match its server, and stays open', async () => {
    const session = await opened({ protocol: PROTOCOL + 1 })
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'This page does not match its server. Reload it to keep working.' })
    expect(session.state.status).toBe('open')
  })

  it('tells the person once, not again with every reconnect', async () => {
    const first = new FakeServer('computes', { welcome: { protocol: PROTOCOL + 1 } })
    const second = new FakeServer('computes', { welcome: { protocol: PROTOCOL + 1 } })
    const links = [first, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    session.state.notice = null // the notice was closed
    first.drop(1006)
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(session.state.notice).toBeNull()
  })
})

describe('a page the server does not let in for its protocol version (D1961)', () => {
  it('says to reload a page whose hello the server refuses, and stops trying', async () => {
    const refusing = new FakeServer('computes')
    refusing.failConnect = new ProtocolError('unsupported_protocol', 'This server speaks version 3 of the protocol, not 4.')
    const session = new Session(() => refusing)
    await expect(session.open()).rejects.toThrow()
    expect(session.state.status).toBe('closed')
    expect(session.state.error).toBe(closeMessage(4426))
  })

  it('says to reload when a reconnect is refused for its version, and stops trying', async () => {
    const first = new FakeServer('computes')
    const refusing = new FakeServer('computes')
    refusing.failConnect = new ProtocolError('unsupported_protocol', 'This server speaks version 4 of the protocol, not 3.')
    const links = [first, refusing]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(1012)
    await session.settled()
    expect(session.state.status).toBe('closed')
    expect(session.state.error).toBe(closeMessage(4426))
    expect(links).toHaveLength(0)
  })

  it('takes the close code 4426 as final', async () => {
    const first = new FakeServer('computes')
    const session = new Session(() => first, { retryDelays: [0] })
    await session.open()
    first.drop(4426)
    expect(session.state.status).toBe('closed')
    expect(session.state.error).toBe(closeMessage(4426))
  })
})
