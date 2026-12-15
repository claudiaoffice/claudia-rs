// The AI page of the server settings (E7.11): what Apply needs, what it sends, and the words of a failure. The server
// puts its sentences for the administrator in English; the page says them in the person's language by the cause.
import type { AiServerStatus } from './admin-api'
import { translate } from './i18n'

const t = translate

export const PROVIDERS = ['stand-in', 'local', 'claude'] as const
export type Provider = (typeof PROVIDERS)[number]

export interface AiForm {
  provider: Provider
  modelDir: string
  device: string
  /** The longest answer of the local model, in tokens. */
  maxTokens: number
  /** The longest answer of Claude, in tokens (E7.2: it has its own). */
  claudeMaxTokens: number
  timeout: number
  model: string
  /** A key typed or pasted just now; empty keeps the saved one. */
  key: string
  removeKey: boolean
  /** The administrator confirmed that document content is sent to Anthropic. */
  confirmed: boolean
}

/** The answer length the page edits: that of the provider that is chosen (the local model's for the stand-in too). */
export function answerLength(form: AiForm): number {
  return form.provider === 'claude' ? form.claudeMaxTokens : form.maxTokens
}

/** Sets the answer length of the provider that is chosen. */
export function setAnswerLength(form: AiForm, tokens: number): void {
  if (form.provider === 'claude') form.claudeMaxTokens = tokens
  else form.maxTokens = tokens
}

/** About how many words a number of tokens is, to the nearest ten (a token is about three quarters of an English word). */
export function approxWords(tokens: number): number {
  return Math.max(0, Math.round((tokens * 0.75) / 10) * 10)
}

/** A length is a whole number of at least one token (the field is empty while somebody retypes it). */
export function lengthIsValid(tokens: unknown): boolean {
  return typeof tokens === 'number' && Number.isInteger(tokens) && tokens >= 1
}

/** What is sent for a length: what was typed when it is a valid one, else what the server has saved (a field that was
 * emptied and left must not turn Apply into an error). */
export function lengthToSend(typed: unknown, saved: number): number {
  return lengthIsValid(typed) ? (typed as number) : saved
}

/** One cause of a failure, in the administrator's words. `detail` is what the server said, used where no sentence is known. */
export function failureSentence(reason: string, context: { model: string; seconds: number }, detail: string): string {
  switch (reason) {
    case 'key_refused':
      return t('Anthropic refused the key.')
    case 'credit_used_up':
      return t('The credit balance at Anthropic is used up.')
    case 'rate_limited':
      return t("Anthropic's rate limit was reached.")
    case 'overloaded':
      return t('Anthropic is overloaded at the moment.')
    case 'unreachable':
      return t('Anthropic cannot be reached from this server.')
    case 'unknown_model':
      return t('Anthropic does not know the model “{model}”.', { model: context.model })
    case 'timed_out':
      return t('Anthropic did not answer within {seconds} seconds.', { seconds: context.seconds })
    default:
      return detail
  }
}

/** What follows from a last error: nothing switches by itself, so the administrator has to. */
export function failureHint(reason: string): string {
  return reason === 'credit_used_up'
    ? t('Questions to Claude fail until credit is added or another provider is chosen.')
    : t('Questions to Claude fail until this is solved or another provider is chosen.')
}

/** What Apply needs, given what the server has saved: Claude needs a key, and the sentence when it was not Claude before. */
export function applyState(form: AiForm, saved: { provider: string; key_set: boolean }) {
  const lengthOk = lengthIsValid(answerLength(form))
  if (form.provider === 'local') return { needsKey: false, needsConfirm: false, canApply: lengthOk && form.modelDir.trim() !== '' }
  if (form.provider !== 'claude') return { needsKey: false, needsConfirm: false, canApply: lengthOk }
  const needsKey = form.key.trim() === '' && (form.removeKey || !saved.key_set)
  const needsConfirm = saved.provider !== 'claude'
  return { needsKey, needsConfirm, canApply: lengthOk && !needsKey && (!needsConfirm || form.confirmed) }
}

/** The `claude` part of what `PUT /settings/ai` takes: the key is sent only when one was typed. */
export function claudePayload(form: AiForm, saved: { max_tokens: number }) {
  return {
    model: form.model.trim(),
    max_tokens: lengthToSend(form.claudeMaxTokens, saved.max_tokens),
    ...(form.key.trim() ? { key: form.key.trim() } : {}),
    ...(form.removeKey && !form.key.trim() ? { remove_key: true } : {}),
    ...(form.confirmed ? { confirm: true } : {}),
  }
}

/** What the AI page says of the AI server (E3.15 S8; mock e3-15-s8-documents-2-ai-server-states): a heading, the lines
 *  under it, and its colour. */
export function aiServerWords(
  status: AiServerStatus,
  t: (msgid: string, vars?: Record<string, string | number>) => string = translate,
): { head: string; lines: string[]; tone: 'busy' | 'good' | 'quiet' | 'bad' } {
  switch (status.state) {
    case 'starting': {
      const seconds = status.seconds ?? 0
      const so_far = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
      return { head: t('Starting the model · {time} so far', { time: so_far }), lines: [t('The AI server is loading the model into memory. A large model takes a few minutes.')], tone: 'busy' }
    }
    case 'ready': {
      const answering = status.answering === null ? 0 : 1
      const waiting = Math.max(0, status.questions - answering)
      return {
        head: answering || waiting ? t('Ready · answering {a}, {w} waiting', { a: answering, w: waiting }) : t('Ready'),
        lines: [t('The AI server answers @ai in every document.')],
        tone: 'good',
      }
    }
    case 'failed':
      return { head: t('The model cannot be loaded'), lines: [status.sentence ?? ''], tone: 'bad' }
    case 'held':
      return {
        head: t('Held down · ended 3 times in 5 minutes'),
        lines: [t('It does not start by itself again: every question would load the model only to see it end.')],
        tone: 'bad',
      }
    case 'stopped':
      return {
        head: t('Stopped · starts with the next question'),
        lines: [
          status.ends > 1 ? t('It ended {n} times in the last 5 minutes.', { n: status.ends }) : t('It ended.'),
          t('Its memory is free again; nothing is lost.'),
        ],
        tone: 'quiet',
      }
    default:
      return { head: t('Not started · starts with the first question'), lines: [], tone: 'quiet' }
  }
}

/** Whether the AI server changed in a way the page's last error may follow: its state, or how often it ended. The
 *  first read is no change. */
export function aiServerChanged(before: AiServerStatus | null, now: AiServerStatus | null): boolean {
  if (!before || !now) return false
  return before.state !== now.state || before.ends !== now.ends
}
