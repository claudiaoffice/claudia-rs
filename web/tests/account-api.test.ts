// Sharing, roles and one's own password, as `session.account` asks for them (E11.9, M1).
import { describe, expect, it, vi } from 'vitest'
import { AccountApi } from '~/lib/account-api'
import { ProtocolError } from '~/lib/protocol'

function api(answer: unknown = { ok: true }, request: () => Promise<unknown> = async () => ({})) {
  const host = { attempt: vi.fn(async () => answer), link: () => ({ request }) as never, reconnect: vi.fn(async () => {}) }
  return { host, account: new AccountApi(host as never) }
}

describe('the account calls', () => {
  it('lets a person in with a role, and says whether it worked', async () => {
    const { host, account } = api()
    expect(await account.addUser('ben', 'Correct-Horse-9', 'viewer')).toBe(true)
    expect(host.attempt).toHaveBeenCalledWith('add_user', { name: 'ben', password: 'Correct-Horse-9', role: 'viewer' })
    expect(await api(false).account.addUser('ben', 'x', 'editor')).toBe(false)
  })

  it('reconnects only once an ownership is accepted', async () => {
    const accepted = api()
    expect(await accepted.account.acceptOwner('pw')).toBe(true)
    expect(accepted.host.reconnect).toHaveBeenCalled()
    const refused = api(false)
    expect(await refused.account.acceptOwner('pw')).toBe(false)
    expect(refused.host.reconnect).not.toHaveBeenCalled()
  })

  it('says what went wrong with a new password in the server’s words, or in general ones', async () => {
    expect(await api(undefined, async () => ({})).account.changePassword('a', 'b')).toBe(true)
    expect(await api(undefined, async () => Promise.reject(new ProtocolError('forbidden', 'that is not your current password'))).account.changePassword('a', 'b')).toBe('that is not your current password')
    expect(await api(undefined, async () => Promise.reject(new Error('boom'))).account.changePassword('a', 'b')).toBe('Something went wrong.')
  })
})
