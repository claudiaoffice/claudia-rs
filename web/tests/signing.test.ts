// Preferences ▸ Signing… (E2.14 #914, D2208, D2209): what the dialog shows and what it asks the shell, without the
// component. The shell is a stand-in that answers as the desktop app would.
import { describe, expect, it } from 'vitest'
import type { SigningAsk, SigningState } from '~/lib/shell-bridge'
import { SigningControl, problemText, signingView } from '~/lib/signing'

const KEY = {
  fingerprint: '9F3AE2B0112233445566778899AABBCCB271008A',
  short: '9F3A E2B0 … B271 008A',
  created: '2026-11-07T09:00:00.000Z',
  userIds: ['Tobi Berger <tobi@example.org>'],
  publicKey: 'xjMEZ0==',
}

function shell(answers: Partial<Record<SigningAsk['type'], SigningState>>, canSign = true) {
  const asked: SigningAsk[] = []
  return {
    asked,
    canSign,
    signing(ask: SigningAsk): Promise<SigningState> {
      asked.push(ask)
      const answer = answers[ask.type]
      return answer ? Promise.resolve(answer) : Promise.reject(new Error('no answer'))
    },
  }
}

describe('signingView', () => {
  it('in a browser: signing cannot be turned on, and the dialog says the desktop app keeps the key', () => {
    expect(signingView(false, null, 'en')).toEqual({ mode: 'browser', on: false, key: null, problem: null })
  })

  it('off with no key: no key is shown', () => {
    expect(signingView(true, { outcome: 'done', on: false }, 'en')).toEqual({ mode: 'off', on: false, key: null, problem: null })
  })

  it('on: the short fingerprint, the day it was created and whose key it is, as the mock-up shows them', () => {
    const view = signingView(true, { outcome: 'done', on: true, key: KEY }, 'en-GB')
    expect(view.mode).toBe('on')
    expect(view.key).toEqual({ short: '9F3A E2B0 … B271 008A', fingerprint: KEY.fingerprint, created: '7 Nov 2026', owner: 'Tobi Berger <tobi@example.org>' })
  })

  it('off with a key kept: the switch is off and the key is not shown (turning on again uses it)', () => {
    const view = signingView(true, { outcome: 'done', on: false, key: KEY }, 'en')
    expect(view.mode).toBe('off')
    expect(view.key).toBeNull()
  })

  it('a refusal keeps how things stand and says why', () => {
    const view = signingView(true, { outcome: 'refused', problem: 'wrong_passphrase', message: 'x', on: false }, 'en')
    expect(view.mode).toBe('off')
    expect(view.problem).toBe('The passphrase does not open this key.')
  })

  it('a cancelled dialog says nothing', () => {
    expect(signingView(true, { outcome: 'cancelled', on: false }, 'en').problem).toBeNull()
  })
})

describe('problemText', () => {
  it.each([
    ['wrong_passphrase', 'The passphrase does not open this key.'],
    ['no_private_key', 'This file holds no private key. Signing needs the key you keep secret.'],
    ['cannot_sign', 'This key can no longer sign.'],
    ['not_a_key', 'This file holds no OpenPGP key.'],
    ['no_key', 'There is no signing key on this computer yet.'],
    ['too_large', 'This key is too large to give to documents: it carries too many signatures.'],
    ['busy', 'Another signing dialog is open.'],
  ])('says %s in the person’s words', (problem, text) => {
    expect(problemText({ outcome: 'refused', problem, message: 'the shell’s words', on: false })).toBe(text)
  })

  it('uses the shell’s words for a failure', () => {
    expect(problemText({ outcome: 'failed', message: 'The keyring is locked.', on: false })).toBe('The keyring is locked.')
  })
})

describe('SigningControl', () => {
  it('asks how signing stands when it starts, only where the shell can sign', async () => {
    const desktop = shell({ signing_status: { outcome: 'done', on: true, key: KEY } })
    const control = new SigningControl(desktop)
    expect((await control.start()).mode).toBe('on')
    expect(desktop.asked).toEqual([{ type: 'signing_status' }])
    const browser = shell({}, false)
    expect((await new SigningControl(browser).start()).mode).toBe('browser')
    expect(browser.asked).toEqual([])
  })

  it('turning on without a key does not ask the shell: it offers Import and Create', async () => {
    const desktop = shell({ signing_status: { outcome: 'done', on: false } })
    const control = new SigningControl(desktop)
    await control.start()
    const view = await control.turn(true)
    expect(view.mode).toBe('choose')
    expect(desktop.asked).toEqual([{ type: 'signing_status' }])
  })

  it('turning on with a key kept asks the shell to turn it on', async () => {
    const desktop = shell({ signing_status: { outcome: 'done', on: false, key: KEY }, signing_turn: { outcome: 'done', on: true, key: KEY } })
    const control = new SigningControl(desktop)
    await control.start()
    expect((await control.turn(true)).mode).toBe('on')
    expect(desktop.asked.at(-1)).toEqual({ type: 'signing_turn', on: true })
  })

  it('[must not break: E2.14] import and create hand the shell no key and no passphrase', async () => {
    // The key risk of D2209 in the dialog: it has no field for either, and asks the shell to do both.
    const desktop = shell({
      signing_status: { outcome: 'done', on: false },
      signing_import: { outcome: 'done', on: true, key: KEY },
      signing_create: { outcome: 'done', on: true, key: KEY },
    })
    const control = new SigningControl(desktop)
    await control.start()
    expect((await control.importKey()).mode).toBe('on')
    expect((await control.createKey(' Tobi Berger ', 'tobi@example.org')).mode).toBe('on')
    expect(desktop.asked.slice(1)).toEqual([
      { type: 'signing_import' },
      { type: 'signing_create', name: 'Tobi Berger', email: 'tobi@example.org' },
    ])
  })

  it('a cancelled import goes back to offering Import and Create', async () => {
    const desktop = shell({ signing_status: { outcome: 'done', on: false }, signing_import: { outcome: 'cancelled', on: false } })
    const control = new SigningControl(desktop)
    await control.start()
    await control.turn(true)
    expect((await control.importKey()).mode).toBe('choose')
  })

  it('a shell that does not answer is a failure the dialog can show', async () => {
    const control = new SigningControl(shell({}))
    const view = await control.start()
    expect(view.problem).toBe('no answer')
  })
})
