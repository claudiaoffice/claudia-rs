// Server settings ▸ Documents (E3.15 S8, #711; mock e3-15-s8-documents-1-page): the words and numbers of the page,
// apart from the page so that a test can read them. What the server keeps comes from `/documents/kept`, what runs
// now from `/documents/in-use`, which the page reads again every few seconds while it is shown.
import type { DocumentsInUse, ProcessSettings, RunningDocument } from './admin-api'
import { translate } from './i18n'

type T = (msgid: string, vars?: Record<string, string | number>) => string

/** How often the page reads what runs now, while it is shown (the AI server is watched as often, D1973). */
export const READ_EVERY_MS = 5000
/** How many open documents the table shows before "Show all". */
export const FIRST_ROWS = 8
/** Past this share of its cap a document's memory is drawn in amber. */
export const MEMORY_WARN = 1 / 3

export type Tone = 'good' | 'warn' | 'quiet' | 'busy'

/** What the state of an open document reads, and its colour. A document that died in the last five minutes and runs
 *  again says so: that is what an administrator looks for. */
export function stateWords(row: RunningDocument, t: T = translate): { label: string; tone: Tone } {
  if (row.state === 'starting') return { label: t('Starting'), tone: 'busy' }
  if (row.deaths > 0) return { label: t('Started again'), tone: 'warn' }
  if (row.state === 'idle') {
    const minutes = Math.floor((row.idle_seconds ?? 0) / 60)
    return { label: minutes ? t('Idle · {n} min', { n: minutes }) : t('Idle'), tone: 'quiet' }
  }
  return { label: t('Running'), tone: 'good' }
}

/** The share of its memory cap an open document holds, `0`–`1`; `null` when its memory or the cap is not known. */
export function memoryShare(row: RunningDocument, capMib: number): number | null {
  if (row.memory === null || capMib <= 0) return null
  return Math.min(1, row.memory / (capMib * 1024 * 1024))
}

/** How many documents are held closed: the count on the sidebar's Documents item, `0` when the page cannot tell. */
export function heldCount(inUse: DocumentsInUse | null): number {
  return inUse?.held.length ?? 0
}

/** The limits as the page edits them: the most open at once, and how the processes are watched. */
export interface Limits extends ProcessSettings {
  most_open: number
}

/** Whether the limits on the page differ from the saved ones. */
export function limitsChanged(draft: Limits, saved: Limits): boolean {
  return (Object.keys(saved) as (keyof Limits)[]).some((key) => Number(draft[key]) !== saved[key])
}

/** How a process that was held closed last ended, in words: the server says it as the log does ("signal SIGKILL",
 *  "exit code 1", or why the watchdog stopped it). */
export function lastEndWords(lastEnd: string, t: T = translate): string {
  const signal = /^signal (SIG\w+)$/.exec(lastEnd)
  if (signal) return t('it was ended by the system ({signal})', { signal: signal[1]! })
  const code = /^exit code (-?\d+)$/.exec(lastEnd)
  if (code) return t('it stopped with an error (exit code {code})', { code: code[1]! })
  return lastEnd
}
