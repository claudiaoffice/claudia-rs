// The AI page's AI server (E3.15 S8, #894; specs/server/documents-page.feature): what it asks the server, and what it
// says in each of the AI server's states.
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { aiServerChanged, aiServerWords } from '~/lib/admin-ai'
import { createAdminApi, type AiServerStatus } from '~/lib/admin-api'

const t = (msgid: string, vars: Record<string, string | number> = {}) =>
  msgid.replace(/\{(\w+)\}/g, (_, key: string) => String(vars[key] ?? `{${key}}`))

function status(over: Partial<AiServerStatus>): AiServerStatus {
  return { state: 'ready', ends: 0, pid: 4821, since: '2026-12-09T14:07:31Z', seconds: 30, sentence: null, questions: 0, answering: null, window: 32768, ...over }
}

describe('the AI server on the AI page', () => {
  it('reads it and starts it again', async () => {
    const seen: string[] = []
    const api = createAdminApi((async (input: string | URL | Request, init?: RequestInit) => {
      seen.push(`${init?.method} ${String(input)}`)
      return { status: 200, ok: true, json: async () => ({ server: null }) } as Response
    }) as typeof fetch)
    await api.aiServer('t')
    await api.startAiServerAgain('t')
    expect(seen).toEqual(['GET /api/admin/ai/server', 'POST /api/admin/ai/server/start-again'])
  })

  it('says how long the model has been loading while it starts', () => {
    expect(aiServerWords(status({ state: 'starting', seconds: 42 }), t)).toMatchObject({ head: 'Starting the model · 0:42 so far', tone: 'busy' })
  })

  it('says what it answers and what waits when it is ready', () => {
    expect(aiServerWords(status({ questions: 3, answering: 4.2 }), t).head).toBe('Ready · answering 1, 2 waiting')
    expect(aiServerWords(status({}), t)).toMatchObject({ head: 'Ready', tone: 'good' })
  })

  it('says that it stopped and starts with the next question, and how often it ended', () => {
    const words = aiServerWords(status({ state: 'stopped', ends: 2, pid: null }), t)
    expect(words.head).toBe('Stopped · starts with the next question')
    expect(words.lines[0]).toBe('It ended 2 times in the last 5 minutes.')
  })

  it('[must not break: E3.15] says that it is held down, in red, after three ends', () => {
    // The key risk on the page: a model held down reads like one that merely stopped, and the administrator waits
    // for a next question to start it, which never comes.
    expect(aiServerWords(status({ state: 'held', ends: 3, pid: null }), t)).toMatchObject({ head: 'Held down · ended 3 times in 5 minutes', tone: 'bad' })
  })

  it('says why the model cannot be loaded, and that a server not started yet starts with the first question', () => {
    expect(aiServerWords(status({ state: 'failed', sentence: 'no GPU' }), t).lines).toEqual(['no GPU'])
    expect(aiServerWords(status({ state: 'not_started', pid: null }), t).head).toBe('Not started · starts with the first question')
  })
})

describe('the last error follows the AI server', () => {
  it('is read again when the AI server changes its state or ends again, not on the first read', () => {
    expect(aiServerChanged(null, status({}))).toBe(false)
    expect(aiServerChanged(status({}), status({ questions: 2, answering: 1 }))).toBe(false)
    expect(aiServerChanged(status({}), status({ state: 'stopped', ends: 1 }))).toBe(true)
    expect(aiServerChanged(status({ state: 'stopped', ends: 1 }), status({ state: 'stopped', ends: 2 }))).toBe(true)
  })

  it('the AI page reads it again without touching what is being edited, and gives Claude\'s advice for Claude only', () => {
    const page = readFileSync(new URL('../app/components/AdminAi.vue', import.meta.url), 'utf8')
    expect(page).toMatch(/<AdminAiServer [^>]*@changed="readLastError"/)
    expect(page).toMatch(/settings\.value\.ai = \{ \.\.\.settings\.value\.ai, answering: s\.ai\.answering, last_error: s\.ai\.last_error \}/)
    expect(page).toMatch(/<template v-if="lastError\.provider === 'claude'">\s*<span class="hint">\{\{ failureHint/)
  })
})
