// Giving the open document my public key (E2.14 #914, D2207). A document keeps the public key each person signs with
// in its own list of people; when signing is on in the desktop app, the page hands the document the public key the app
// answers with, every time the document opens. The server keeps the first key it gets for a person (D2202): the same
// key again changes nothing, another is refused, and what the page then says is #916. Never more than the public key:
// the page does not have more (D2209).
import { ProtocolError } from './protocol'
import type { SigningShell } from './signing'

/** What became of it: `given` (kept now), `had` (the document had it), `off` (nothing to give: signing is off, no key,
 * or a browser), `taken` (the document holds another key of mine), `unavailable` (the server keeps no signing keys),
 * `failed` (the desktop app or the server failed; the document opens all the same). */
export type Handover = 'given' | 'had' | 'off' | 'taken' | 'unavailable' | 'failed'

export type KeyRequest = (method: 'set_signing_key', params: { key: string }) => Promise<{ kept: boolean }>

/** Give the document my public key if signing is on. Never throws. */
export async function giveSigningKey(shell: SigningShell | null, request: KeyRequest): Promise<Handover> {
  if (!shell?.canSign) return 'off'
  let publicKey: string
  try {
    const state = await shell.signing({ type: 'signing_status' })
    if (!state.on || !state.key) return 'off'
    publicKey = state.key.publicKey
  } catch {
    return 'failed'
  }
  try {
    const answer = await request('set_signing_key', { key: publicKey })
    return answer.kept ? 'given' : 'had'
  } catch (error) {
    if (error instanceof ProtocolError && error.code === 'signing_key_taken') return 'taken'
    if (error instanceof ProtocolError && error.code === 'unavailable') return 'unavailable'
    return 'failed'
  }
}
