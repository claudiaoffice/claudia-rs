// D2162, D2163 (E3.2): the page says in its hello which protocol version it was built for, from the server's own
// description, and a server lets in only a page that speaks its own version: there is no backward compatibility yet.
// A page kept open across an update of its server is refused at its next connect, and told to reload.
import { describe, expect, it } from 'vitest'
import { closeMessage, ProtocolError } from '~/lib/protocol'
import { Session } from '~/lib/session'
import { FakeServer } from './support/fake-server'

describe('a page the server does not let in for its protocol version (D2162)', () => {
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
