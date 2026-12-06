// D1961 (E3.2): the page knows the protocol version it was built for, from the server's own description. A welcome that
// names another one means the page and its server do not match (usually a page kept across an update of the server):
// the person is told once to reload it, and the page goes on working.
import { describe, expect, it } from 'vitest'
import { PROTOCOL } from '~/lib/protocol.generated'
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
})
