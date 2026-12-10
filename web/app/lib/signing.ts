// Preferences ▸ Signing… (E2.14 #914, D2208): what the dialog shows and what it asks the desktop app. The page never
// sees a key file, a private key or a passphrase: the desktop app asks for those in windows of its own (D2209); the
// dialog only asks it to, and shows what it answers.
import { translate as t } from './i18n'
import type { SigningAsk, SigningState } from './shell-bridge'

/** `browser`: signing needs the desktop app; `off` / `on`: the switch; `choose`: Import a key… or Create a key. */
export type SigningMode = 'browser' | 'off' | 'on' | 'choose'

export interface ShownKey {
  short: string
  fingerprint: string
  /** The day it was created, as the person's language writes a date. */
  created: string
  /** Whose key it says it is: its first user id. */
  owner: string
}

export interface SigningView {
  mode: SigningMode
  on: boolean
  key: ShownKey | null
  problem: string | null
}

/** What the dialog shows for the shell's last answer (`null`: none yet). */
export function signingView(canSign: boolean, state: SigningState | null, locale: string): SigningView {
  if (!canSign) return { mode: 'browser', on: false, key: null, problem: null }
  const on = state?.on === true
  const key = on && state?.key ? shown(state.key, locale) : null
  return { mode: on ? 'on' : 'off', on, key, problem: state ? problemText(state) : null }
}

/** Why a request did not do what was asked, in the person's words (`null`: it did, or she cancelled). The page says
 * the known reasons itself, in her language; for anything else, and for failures, it shows the desktop app's words. */
export function problemText(state: SigningState): string | null {
  if (state.outcome === 'done' || state.outcome === 'cancelled') return null
  const known: Record<string, string> = {
    wrong_passphrase: t('The passphrase does not open this key.'),
    no_private_key: t('This file holds no private key. Signing needs the key you keep secret.'),
    cannot_sign: t('This key can no longer sign.'),
    not_a_key: t('This file holds no OpenPGP key.'),
    no_key: t('There is no signing key on this computer yet.'),
    too_large: t('This key is too large to give to documents: it carries too many signatures.'),
    busy: t('Another signing dialog is open.'),
    no_passphrase: t('A signing key is kept locked by a passphrase.'),
  }
  if (state.outcome === 'refused' && state.problem && known[state.problem]) return known[state.problem]!
  return state.message || t('Signing could not be set up.')
}

function shown(key: NonNullable<SigningState['key']>, locale: string): ShownKey {
  const created = new Date(key.created)
  const day = Number.isNaN(created.getTime())
    ? key.created
    : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }).format(created)
  return { short: key.short, fingerprint: key.fingerprint, created: day, owner: key.userIds[0] ?? '' }
}

/** What the dialog needs of the shell bridge. */
export interface SigningShell {
  readonly canSign: boolean
  signing(ask: SigningAsk): Promise<SigningState>
}

/** The dialog's steps: each asks the desktop app (or not) and returns what to show next. */
export class SigningControl {
  private state: SigningState | null = null

  constructor(
    private readonly shell: SigningShell,
    private readonly locale: string = 'en',
  ) {}

  /** How signing stands, asked when the dialog opens. */
  async start(): Promise<SigningView> {
    if (!this.shell.canSign) return this.view()
    return this.ask({ type: 'signing_status' })
  }

  /** The switch. On with no key kept offers Import and Create instead of asking the desktop app. */
  async turn(on: boolean): Promise<SigningView> {
    if (on && !this.state?.key) return this.choose()
    return this.ask({ type: 'signing_turn', on })
  }

  /** Change…: offer Import and Create again, the kept key staying as it is until another is kept. */
  change(): SigningView {
    return this.choose()
  }

  /** Back from Import and Create, nothing changed. */
  back(): SigningView {
    return this.view()
  }

  /** Import a key…: the desktop app's Open dialog and passphrase window do the rest. */
  async importKey(): Promise<SigningView> {
    return this.ask({ type: 'signing_import' }, true)
  }

  /** Create a key for `name` and `email` (they go into the public key); the desktop app asks for the passphrase. */
  async createKey(name: string, email: string): Promise<SigningView> {
    return this.ask({ type: 'signing_create', name: name.trim(), email: email.trim() }, true)
  }

  private async ask(ask: SigningAsk, choosing = false): Promise<SigningView> {
    try {
      this.state = await this.shell.signing(ask)
    } catch (error) {
      return { ...this.view(), problem: error instanceof Error ? error.message : String(error) }
    }
    const view = this.view()
    return choosing && this.state.outcome !== 'done' ? { ...view, mode: 'choose' } : view
  }

  private choose(): SigningView {
    return { ...this.view(), mode: 'choose', problem: null }
  }

  private view(): SigningView {
    return signingView(this.shell.canSign, this.state, this.locale)
  }
}
