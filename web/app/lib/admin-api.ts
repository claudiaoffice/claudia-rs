// Talking to a server's own /api/admin/* (E3.11, D151-D155): the settings pages' API, signed in to separately from
// any document. These pages are only ever reached by navigating to that server's own /admin/ (server-bookmarks.ts
// never fetches a different origin in the page), so every call here is a plain relative fetch — no server address
// to carry around, no CORS to worry about.
//
// Field names are kept exactly as the wire sends them (snake_case), the same choice protocol.ts makes for the
// document socket: one less mapping layer, and the tests can compare directly against what the server returns.

import type { CheckAnswer, FontsPage, MayGo, RemovalPreview } from './admin-fonts'
import type { TemplateCheck, TemplatesPage } from './admin-templates'
import { languageNow, translate as t } from './i18n'

export class AdminApiError extends Error {
  constructor(
    public status: number,
    message: string,
    /** For 429, a sign-in that came too soon after failed ones: the seconds to wait (D1266). */
    public retryAfter?: number,
    /** For a provider that refused what the administrator applied (E7.11): the cause, like `key_refused`. */
    public reason?: string,
    /** The whole answer, for a refusal that carries more than its sentence (a removal whose counts changed). */
    public answer?: unknown,
  ) {
    super(message)
  }
}

export interface AdminStatus {
  needs_administrator: boolean
  exposed: boolean
  /** The earliest-added administrator's name, or `null` if there is none yet. A hint for a default label
   *  (server-bookmarks.ts), never a credential and never required to be signed in. */
  administrator: string | null
  /** The server's own name (D1060), `null` while nobody named it; missing from an older server. The pages' label
   *  prefers it to the administrator's (server-bookmarks.ts, D168). */
  name?: string | null
  /** Does `setup` ask for the setup code (SEC-12, D1371)? Never the code itself. Missing from an older server. */
  setup_code?: boolean
}

/** When the administrators were last reset from the server's console, and who they were (D1375). */
export interface ResetNote {
  at: string
  previous: string[]
}

/** Whether to offer becoming this server's first administrator (`FirstAdminSetup.vue`) — true whenever nobody
 *  has ever become one, regardless of `needs_administrator`. That flag also requires the server to be exposed
 *  beyond loopback (D152: a loopback-only server is never *forced* through this screen), so it stays `false` even
 *  with zero administrators on the common local-only server. This is the other half: someone who navigates to
 *  the settings pages directly can still *choose* to set one up, so the screen must still be reachable then. */
export function hasNoAdministrator(status: Pick<AdminStatus, 'administrator'>): boolean {
  return status.administrator === null
}

/** Which screen the server settings show: becoming the first administrator, signing in, or the settings. Somebody
 *  signed in always sees the settings, also right after naming the first administrator, while the status read when
 *  the page loaded still says there is none (CODE-48). */
export function adminScreen(noAdministrator: boolean, signedIn: string | null): 'setup' | 'sign-in' | 'settings' {
  if (signedIn) return 'settings'
  return noAdministrator ? 'setup' : 'sign-in'
}

export interface AdminAccount {
  name: string
  added: string
  /** Whether this is the administrator the request was signed in as. */
  you: boolean
}

export interface Changed {
  by: string
  at: string
}

export interface AiSettings {
  /** What answers `@ai`: `stand-in`, `local` or `claude`. */
  provider: string
  model_dir: string | null
  device: string
  max_tokens: number
  timeout: number
  claude: {
    model: string
    /** The longest answer Claude may give, in tokens; the local model's is `max_tokens` above. */
    max_tokens: number
    /** Who confirmed that document content is sent to Anthropic, and when; `null` before anybody did. */
    confirmed: Changed | null
    /** The key is never sent here: whether there is one, its last four characters, and whether the operator gave it. */
    key_set: boolean
    key_tail: string | null
    key_from_operator: boolean
  }
}

/** What the server says about answering now, apart from what was saved (`answering`, `last_error`). */
export interface AiState {
  answering: { provider: string; label: string; remote: boolean; note: string }
  last_error: { provider: string; reason: string; sentence: string; when: string } | null
}

/** What `PUT /settings/ai` takes: everything saved, and for Claude the key (only when typed) and the confirmation. */
export interface AiRequest {
  provider: string
  model_dir: string | null
  device: string
  max_tokens: number
  timeout: number
  claude: { model: string; max_tokens?: number; key?: string; remove_key?: boolean; confirm?: boolean }
}

export interface TypesetSettings {
  xelatex: string | null
  pdftocairo: string | null
}

export interface TypesetDiagnosis {
  ok: boolean
  detail: string
}

export interface SecuritySettings {
  kdf_target_seconds: number
}

/** The cost of password hashing in force for new documents, and whether this server has measured itself yet (D1267). */
export interface KdfView {
  target_seconds: number
  iterations: number
  memory_kib: number
  lanes: number
  measured: boolean
}

/** Server settings ▸ Writing tools (E17.2, D1856): the language detector the glasses read words with, by name. */
export interface WritingSettings {
  detector: string
}

/** The language detectors the server has (Claudia's own, then those of its detectors folder), the one in use, and the
 *  detector files it left out at start with why. */
export interface DetectorsView {
  available: { name: string; version: string }[]
  in_use: string | null
  left_out: { file: string; why: string }[]
}

export interface ServerSettingsView {
  max_documents: number
  /** The most documents open at once (D1888). */
  most_open_documents: number
  /** How the supervisor watches the document processes (D1886). */
  processes: ProcessSettings
  /** The server's own name (D1060); `null` while nobody named it, and a document's history says "this server". */
  name: string | null
  access_secret_set: boolean
  ai: AiSettings & AiState
  typeset: TypesetSettings
  typeset_diagnosis: Record<string, TypesetDiagnosis>
  security: SecuritySettings
  /** `null` for a server that keeps no sealed documents. */
  kdf: KdfView | null
  writing: WritingSettings
  detectors: DetectorsView
  changed: Record<string, Changed>
}

/** How the supervisor watches the document processes (D1886): when a document that does not answer is logged and
 *  stopped, and the most memory its process may take (`0`: no limit). */
export interface ProcessSettings {
  stall_log_seconds: number
  stall_kill_seconds: number
  memory_mib: number
}

/** Server settings ▸ Documents, what the server keeps (E3.15 S8): by app, the largest, the free disk (`null` for a
 *  server keeping its documents in memory). */
export interface DocumentsKept {
  documents: number
  max_documents: number
  bytes: number
  apps: { app: string; documents: number; bytes: number; modified: string | null }[]
  largest: { app: string; id: string; bytes: number }[]
  disk: { free: number; total: number } | null
}

/** One open document's process (E3.15 S8): `memory` is the bytes it and its workers hold in RAM. */
export interface RunningDocument {
  app: string
  id: string
  people: number
  state: 'running' | 'starting' | 'idle'
  idle_seconds: number | null
  memory: number | null
  /** How often its process died in the last five minutes; three hold it closed (D1886). */
  deaths: number
}

export interface HeldDocument {
  app: string
  id: string
  since: string
  last_end: string
}

/** Server settings ▸ Documents, what runs now (E3.15 S8). `separate` is false on a server whose documents run in
 *  its own process: it has no processes to list. */
export interface DocumentsInUse {
  separate: boolean
  documents: RunningDocument[]
  held: HeldDocument[]
  memory: number | null
  most_open: number | null
}

/** How the AI server of the local model is (E3.15 S8, D1970, D1973), for the AI page. */
export interface AiServerStatus {
  state: 'not_started' | 'starting' | 'ready' | 'failed' | 'stopped' | 'held'
  /** Its ends in the last five minutes; three hold it down. */
  ends: number
  pid: number | null
  since: string | null
  /** The seconds it has run: while it starts, how long the model has been loading. */
  seconds: number | null
  /** Why the model cannot be loaded (`failed`). */
  sentence: string | null
  /** The questions it has: the one it answers and those that wait. */
  questions: number
  /** For how many seconds it has been answering the present question; `null` while it answers none. */
  answering: number | null
  window: number | null
}

export type AdminApi = ReturnType<typeof createAdminApi>

/** What Add fonts… sends to make a collection (E3.13 f, D1041). */
export interface NewFontCollection {
  files: string[]
  name: string
  licence: string
  may_go: MayGo
}

/** Everything the settings pages call, bound to one `fetch` implementation — a real one in the browser, a fake one
 *  in a test (the same injection `i18n.ts`'s `loadCatalog` uses, just once here instead of on every function), and to
 *  the App Language the server is asked to answer in (the page's own, by default). */
export function createAdminApi(fetchImpl: typeof fetch = fetch, language: () => string = languageNow) {
  async function call<T>(method: string, path: string, body?: unknown, token?: string, raw?: { data: Blob; name: string }): Promise<T> {
    // CODE-92: the server says its refusals in the App Language of this page, as a document's connection does (D31)
    const headers: Record<string, string> = { 'accept-language': language() }
    if (body !== undefined) headers['content-type'] = 'application/json'
    if (raw) headers['x-claudia-name'] = encodeURIComponent(raw.name)
    if (token) headers.authorization = `Bearer ${token}`
    const sent = raw ? raw.data : body === undefined ? undefined : JSON.stringify(body)
    const response = await fetchImpl(`/api/admin${path}`, { method, headers, body: sent })
    if (response.status === 204) return undefined as T
    let parsed: unknown = null
    try {
      parsed = await response.json()
    } catch {
      /* an empty or non-JSON body: `parsed` stays null, which only matters if the response was not ok */
    }
    if (!response.ok) {
      const detail = (parsed as { detail?: unknown })?.detail
      const wait = (parsed as { retry_after?: unknown })?.retry_after
      throw new AdminApiError(
        response.status,
        typeof detail === 'string' ? detail : t('The server answered with an error ({status}).', { status: response.status }),
        typeof wait === 'number' ? wait : undefined,
        typeof (parsed as { reason?: unknown })?.reason === 'string' ? (parsed as { reason: string }).reason : undefined,
        parsed,
      )
    }
    return parsed as T
  }

  return {
    status: (): Promise<AdminStatus> => call('GET', '/status'),
    setup: (name: string, password: string, code: string): Promise<{ token: string; admin: AdminAccount }> =>
      call('POST', '/setup', { name, password, code }),
    /** 204 if `code` is this run's setup code (a try, D1371); throws 403, 409 or 429 otherwise. */
    checkSetupCode: (code: string): Promise<void> => call('POST', '/setup-code', { code }),
    resetNote: (token: string): Promise<ResetNote | null> => call('GET', '/reset-note', undefined, token),
    dismissResetNote: (token: string): Promise<void> => call('DELETE', '/reset-note', undefined, token),
    login: (name: string, password: string): Promise<{ token: string; admin: AdminAccount }> => call('POST', '/login', { name, password }),
    logout: (token: string): Promise<void> => call('POST', '/logout', undefined, token),
    me: (token: string): Promise<{ name: string }> => call('GET', '/me', undefined, token),

    listAdmins: (token: string): Promise<AdminAccount[]> => call('GET', '/admins', undefined, token),
    addAdmin: (token: string, name: string, password: string): Promise<AdminAccount> => call('POST', '/admins', { name, password }, token),
    removeAdmin: (token: string, name: string): Promise<void> => call('DELETE', `/admins/${encodeURIComponent(name)}`, undefined, token),
    changeAdminPassword: (token: string, name: string, password: string): Promise<void> =>
      call('POST', `/admins/${encodeURIComponent(name)}/password`, { password }, token),

    getSettings: (token: string): Promise<ServerSettingsView> => call('GET', '/settings', undefined, token),
    setServerName: (token: string, name: string): Promise<ServerSettingsView> => call('PUT', '/settings/name', { name }, token),
    setMaxDocuments: (token: string, maxDocuments: number): Promise<ServerSettingsView> =>
      call('PUT', '/settings/max-documents', { max_documents: maxDocuments }, token),
    setMostOpenDocuments: (token: string, mostOpen: number): Promise<ServerSettingsView> =>
      call('PUT', '/settings/most-open-documents', { most_open_documents: mostOpen }, token),
    setProcesses: (token: string, processes: ProcessSettings): Promise<ServerSettingsView> => call('PUT', '/settings/processes', processes, token),

    // Server settings ▸ Documents (E3.15 S8): what is kept, what runs now, and opening a document held closed again.
    documentsKept: (token: string): Promise<DocumentsKept> => call('GET', '/documents/kept', undefined, token),
    documentsInUse: (token: string): Promise<DocumentsInUse> => call('GET', '/documents/in-use', undefined, token),
    reopenDocument: (token: string, app: string, id: string): Promise<void> =>
      call('POST', `/documents/held/${encodeURIComponent(app)}/${encodeURIComponent(id)}/reopen`, undefined, token),
    revealAccessSecret: (token: string): Promise<{ access_secret: string | null }> => call('GET', '/settings/access-secret', undefined, token),
    putAccessSecret: (token: string, accessSecret: string | null): Promise<ServerSettingsView> =>
      call('PUT', '/settings/access-secret', { access_secret: accessSecret }, token),
    rotateAccessSecret: (token: string): Promise<ServerSettingsView & { access_secret: string }> =>
      call('POST', '/settings/access-secret/rotate', undefined, token),
    /** The AI server of the local model (E3.15 S8); `null` where the local model does not run in one. */
    aiServer: (token: string): Promise<{ server: AiServerStatus | null }> => call('GET', '/ai/server', undefined, token),
    startAiServerAgain: (token: string): Promise<{ server: AiServerStatus }> => call('POST', '/ai/server/start-again', undefined, token),
    setAi: (token: string, settings: AiRequest): Promise<ServerSettingsView> => call('PUT', '/settings/ai', settings, token),
    setSecurity: (token: string, settings: SecuritySettings): Promise<ServerSettingsView> => call('PUT', '/settings/security', settings, token),
    setWriting: (token: string, settings: WritingSettings): Promise<ServerSettingsView> => call('PUT', '/settings/writing', settings, token),
    setTypeset: (token: string, settings: TypesetSettings): Promise<ServerSettingsView> => call('PUT', '/settings/typeset', settings, token),

    // Server settings ▸ Fonts (E3.13 f, D1041): every change answers the whole page.
    fontsPage: (token: string): Promise<FontsPage> => call('GET', '/fonts', undefined, token),
    /** Holds one file for Add fonts… (the bytes as the body, as `/api/uploads` takes them); nothing is added yet. */
    holdFontFile: (token: string, data: Blob, name: string): Promise<{ token: string; name: string; size: number }> =>
      call('POST', '/fonts/files', undefined, token, { data, name }),
    /** Lets go of held files that will not be added (Cancel, Start again, a failed upload), CODE-49. */
    dropFontFiles: (token: string, files: string[]): Promise<{ dropped: number }> => call('DELETE', '/fonts/files', { files }, token),
    checkFonts: (token: string, files: string[]): Promise<CheckAnswer> => call('POST', '/fonts/check', { files }, token),
    addFontCollection: (token: string, collection: NewFontCollection): Promise<FontsPage> => call('POST', '/fonts/collections', collection, token),
    renameFontCollection: (token: string, id: string, name: string): Promise<FontsPage> =>
      call('PATCH', `/fonts/collections/${encodeURIComponent(id)}`, { name }, token),
    /** Remove a collection, saying what the page showed would be deleted (`removal`): when that changed meanwhile the
     *  server removes nothing and refuses with the new counts (edge case 22; `changedRemoval`). */
    removeFontCollection: (token: string, id: string, removal: RemovalPreview): Promise<FontsPage> =>
      call('DELETE', `/fonts/collections/${encodeURIComponent(id)}`, { removal }, token),
    /** What removing a collection deletes, and how many documents open now ask for its fonts (D1805). */
    fontCollectionRemoval: (token: string, id: string): Promise<RemovalPreview> =>
      call('GET', `/fonts/collections/${encodeURIComponent(id)}/removal`, undefined, token),
    /** The switch "Get open fonts when a document asks for them" and the limit for fonts got, in bytes (D1803). */
    changeGetting: (token: string, change: { on?: boolean; limit?: number }): Promise<FontsPage> => call('PATCH', '/fonts/getting', change, token),

    // Server settings ▸ Templates (E10.22, D1537): the file is the body, sent to check it and sent again to add it.
    templatesPage: (token: string): Promise<TemplatesPage> => call('GET', '/templates', undefined, token),
    checkTemplate: (token: string, data: Blob, name: string): Promise<TemplateCheck> =>
      call('POST', '/templates/check', undefined, token, { data, name }),
    addTemplate: (token: string, data: Blob, name: string): Promise<TemplatesPage> =>
      call('POST', '/templates', undefined, token, { data, name }),
    removeTemplate: (token: string, id: string): Promise<TemplatesPage> =>
      call('DELETE', `/templates/${encodeURIComponent(id)}`, undefined, token),
  }
}

/** The browser's own `fetch`, bound once — what every component imports; tests import `createAdminApi` instead. */
export const adminApi = createAdminApi()
