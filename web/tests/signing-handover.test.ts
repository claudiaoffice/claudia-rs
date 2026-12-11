// Giving the open document my public key (E2.14 #914, D2207): when signing is on in the desktop app, the page hands
// the document the public key the app answers with; the server keeps the first one (D2202).
import { describe, expect, it } from 'vitest'
import { ProtocolError } from '~/lib/protocol'
import type { SigningAsk, SigningState } from '~/lib/shell-bridge'
import { giveSigningKey } from '~/lib/signing-handover'

const KEY = {
  fingerprint: '9F3AE2B0112233445566778899AABBCCB271008A',
  short: '9F3A E2B0 … B271 008A',
  created: '2026-11-07T09:00:00.000Z',
  userIds: ['Tobi <tobi@example.org>'],
  publicKey: 'xjMEZ0==',
}

function shell(state: SigningState | Error, canSign = true) {
  const asked: SigningAsk[] = []
  return {
    asked,
    canSign,
    signing(ask: SigningAsk): Promise<SigningState> {
      asked.push(ask)
      return state instanceof Error ? Promise.reject(state) : Promise.resolve(state)
    },
  }
}

function server(answer: { kept: boolean } | ProtocolError) {
  const calls: Array<[string, Record<string, unknown>]> = []
  const request = (method: string, params: Record<string, unknown>) => {
    calls.push([method, params])
    return answer instanceof ProtocolError ? Promise.reject(answer) : Promise.resolve(answer)
  }
  return { calls, request }
}

describe('giveSigningKey', () => {
  it('[must not break: E2.14] gives the document the public key the desktop app answers with, and only that', async () => {
    // The key risk on the page's side of D2207: the document gets my public key, as the app hands it out, by the
    // one method that keeps it, and nothing else of the key.
    const document = server({ kept: true })
    expect(await giveSigningKey(shell({ outcome: 'done', on: true, key: KEY }), document.request)).toBe('given')
    expect(document.calls).toEqual([['set_signing_key', { key: 'xjMEZ0==' }]])
  })

  it('says when the document had the key already', async () => {
    expect(await giveSigningKey(shell({ outcome: 'done', on: true, key: KEY }), server({ kept: false }).request)).toBe('had')
  })

  it.each([
    ['signing is off', { outcome: 'done', on: false, key: KEY } as SigningState],
    ['no key is kept', { outcome: 'done', on: false } as SigningState],
  ])('gives nothing when %s', async (_why, state) => {
    const document = server({ kept: true })
    expect(await giveSigningKey(shell(state), document.request)).toBe('off')
    expect(document.calls).toEqual([])
  })

  it('in a browser asks nothing and gives nothing', async () => {
    const desktop = shell({ outcome: 'done', on: true, key: KEY }, false)
    const document = server({ kept: true })
    expect(await giveSigningKey(desktop, document.request)).toBe('off')
    expect(desktop.asked).toEqual([])
    expect(document.calls).toEqual([])
    expect(await giveSigningKey(null, document.request)).toBe('off')
  })

  it('says when the document holds another key of mine (what then is #916)', async () => {
    const taken = new ProtocolError('signing_key_taken', 'this document already holds another signing key for you')
    expect(await giveSigningKey(shell({ outcome: 'done', on: true, key: KEY }), server(taken).request)).toBe('taken')
  })

  it('says when the server keeps no signing keys', async () => {
    const none = new ProtocolError('unavailable', 'this server does not keep signing keys')
    expect(await giveSigningKey(shell({ outcome: 'done', on: true, key: KEY }), server(none).request)).toBe('unavailable')
  })

  it('never throws: a desktop app or a server that fails is a failure, the document opens all the same', async () => {
    expect(await giveSigningKey(shell(new Error('no answer')), server({ kept: true }).request)).toBe('failed')
    const broken = new ProtocolError('bad_request', 'the signing key holds a secret key')
    expect(await giveSigningKey(shell({ outcome: 'done', on: true, key: KEY }), server(broken).request)).toBe('failed')
  })
})
