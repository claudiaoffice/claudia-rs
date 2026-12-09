// Server settings ▸ Documents (E3.15 S8, #893; specs/server/documents-page.feature): what the page asks the server,
// and the words and numbers it shows for what runs now.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { createAdminApi, type DocumentsInUse, type RunningDocument } from '~/lib/admin-api'
import { heldCount, lastEndWords, limitsChanged, memoryShare, stateWords } from '~/lib/admin-documents'

const t = (msgid: string, vars: Record<string, string | number> = {}) =>
  msgid.replace(/\{(\w+)\}/g, (_, key: string) => String(vars[key] ?? `{${key}}`))

function row(over: Partial<RunningDocument> = {}): RunningDocument {
  return { app: 'composes', id: 'plan', people: 1, state: 'running', idle_seconds: null, memory: 600 * 1024 * 1024, deaths: 0, ...over }
}

function recording(body: unknown = {}) {
  const seen: { url: string; method?: string; body?: unknown }[] = []
  const api = createAdminApi((async (input: string | URL | Request, init?: RequestInit) => {
    seen.push({ url: String(input), method: init?.method, body: init?.body ? JSON.parse(String(init.body)) : undefined })
    return { status: init?.method === 'POST' ? 204 : 200, ok: true, json: async () => body } as Response
  }) as typeof fetch)
  return { api, seen }
}

describe('what the Documents page asks the server', () => {
  it('reads what is kept and what runs, and opens a held document again by its app and id', async () => {
    const { api, seen } = recording()
    await api.documentsKept('t')
    await api.documentsInUse('t')
    await api.reopenDocument('t', 'composes', 'q3 figures')
    expect(seen.map((s) => `${s.method} ${s.url}`)).toEqual([
      'GET /api/admin/documents/kept',
      'GET /api/admin/documents/in-use',
      'POST /api/admin/documents/held/composes/q3%20figures/reopen',
    ])
  })

  it('saves the most open documents and how the processes are watched', async () => {
    const { api, seen } = recording()
    await api.setMostOpenDocuments('t', 10)
    await api.setProcesses('t', { stall_log_seconds: 5, stall_kill_seconds: 120, memory_mib: 2048 })
    expect(seen).toEqual([
      { url: '/api/admin/settings/most-open-documents', method: 'PUT', body: { most_open_documents: 10 } },
      { url: '/api/admin/settings/processes', method: 'PUT', body: { stall_log_seconds: 5, stall_kill_seconds: 120, memory_mib: 2048 } },
    ])
  })
})

describe('the state of an open document', () => {
  it('[must not break: E3.15] a document that died and runs again says it was started again', () => {
    // The key risk of the page's list: a document that keeps crashing reads "Running" like any other, and the
    // administrator looking for trouble does not find it.
    expect(stateWords(row({ deaths: 1 }), t)).toEqual({ label: 'Started again', tone: 'warn' })
    expect(stateWords(row(), t)).toEqual({ label: 'Running', tone: 'good' })
  })

  it('says idle with the minutes since it was used, and starting while somebody comes in', () => {
    expect(stateWords(row({ state: 'idle', people: 0, idle_seconds: 14 * 60 + 5 }), t).label).toBe('Idle · 14 min')
    expect(stateWords(row({ state: 'idle', people: 0, idle_seconds: 30 }), t).label).toBe('Idle')
    expect(stateWords(row({ state: 'starting', deaths: 1 }), t)).toEqual({ label: 'Starting', tone: 'busy' })
  })

  it('draws its memory against the cap, and nothing where either is not known', () => {
    expect(memoryShare(row({ memory: 1024 * 1024 * 1024 }), 4096)).toBe(0.25)
    expect(memoryShare(row({ memory: 8 * 1024 * 1024 * 1024 }), 4096)).toBe(1)
    expect(memoryShare(row({ memory: null }), 4096)).toBeNull()
    expect(memoryShare(row(), 0)).toBeNull()
  })
})

describe('documents held closed', () => {
  it('are counted for the sidebar', () => {
    const inUse: DocumentsInUse = { separate: true, documents: [], held: [{ app: 'composes', id: 'plan', since: '', last_end: '' }], memory: 0, most_open: 50 }
    expect(heldCount(inUse)).toBe(1)
    expect(heldCount(null)).toBe(0)
  })

  it('say how the last process ended in words', () => {
    expect(lastEndWords('signal SIGKILL', t)).toBe('it was ended by the system (SIGKILL)')
    expect(lastEndWords('exit code 1', t)).toBe('it stopped with an error (exit code 1)')
    expect(lastEndWords('the watchdog: its loop did not answer for 120 s', t)).toBe('the watchdog: its loop did not answer for 120 s')
  })
})

describe('the limits', () => {
  it('are changed when any field differs from what is saved, a typed number included', () => {
    const saved = { most_open: 50, stall_log_seconds: 5, stall_kill_seconds: 120, memory_mib: 4096 }
    expect(limitsChanged({ ...saved }, saved)).toBe(false)
    expect(limitsChanged({ ...saved, memory_mib: 2048 }, saved)).toBe(true)
    expect(limitsChanged({ ...saved, most_open: '50' as unknown as number }, saved)).toBe(false)
  })
})

describe('the page', () => {
  const source = readFileSync(new URL('../app/components/AdminDocuments.vue', import.meta.url), 'utf8')

  it('reads what runs again only while it is shown, and stops when it is left', () => {
    expect(source).toMatch(/document\.visibilityState === 'visible'/)
    expect(source).toMatch(/onUnmounted\(\(\) => \{\s*clearInterval\(timer\)/)
  })

  it('asks before a document held closed is opened again, in its own dialog', () => {
    expect(source).toMatch(/@click="toReopen = held"/)
    expect(source).toMatch(/<Modal v-if="toReopen"/)
  })
})
