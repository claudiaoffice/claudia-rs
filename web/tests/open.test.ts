import { describe, expect, it } from 'vitest'
import { OPENABLE, appOfAddress, appOfFileName, startPageAction, appOfServer, fetchDocsListing, filterListed, isSlides, openSession, openableFor, placeUpload, sendFile, type Upload } from '~/lib/open'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import { Session } from '~/lib/session'
import { SlideSession } from '~/lib/slide-session'
import { FakeServer, type AppName } from './support/fake-server'

/** A fetch stand-in that answers with a given status and JSON body, the same shape admin-api.test.ts's own uses. */
function fakeFetch(status: number, body?: unknown): typeof fetch {
  return (async () => ({
    status,
    ok: status >= 200 && status < 300,
    json: async () => body,
  })) as unknown as typeof fetch
}

const welcome = (app: string, role: Welcome['role'] = 'owner'): Welcome => ({
  user: 'ann',
  role,
  doc: 'd',
  app,
  branch: 'main',
  revision: null,
  id: 1,
  color: '#e6194b',
  people: [],
  presence: [],
  checkpoints: [],
  limits: { max_text: 100 },
  branches: [{ name: 'main', head: null, active: true, forked_from: null }],
  proposal: null,
  returned: null,
})

/** A factory like the open dialog's: only the first connection may create the document. */
type Connection = FakeServer & { create: boolean }

/** A server of the app the welcome names, and whether this connection was the one that made the document. */
function connection(hello: Welcome, create: boolean): Connection {
  const server = new FakeServer(hello.app as AppName, { welcome: hello }).on('add_sheet', () => ({ sheet: 's1', revision: 'main:1' }))
  return Object.assign(server, { create })
}

function links(hello: Welcome, create: boolean) {
  const made: Connection[] = []
  return { made, factory: () => (made.push(connection(hello, create && made.length === 0)), made.at(-1)!) }
}

describe('what an older version of claudia made', () => {
  it('is named as the device says it', async () => {
    const answer = { app: 'composes', documents: [], made_by_older_version: ['Thesis', 7] }
    const listing = await fetchDocsListing('http://d', (async () => new Response(JSON.stringify(answer))) as typeof fetch)
    expect(listing).toMatchObject({ madeByOlderVersion: ['Thesis'] })
  })
})

describe('openSession', () => {
  it('opens a presentation in a slide session', async () => {
    const { made, factory } = links(welcome('creates'), true)
    const session = await openSession(factory)
    expect(session).toBeInstanceOf(SlideSession)
    expect(isSlides(session)).toBe(true)
    expect(made[0]!.create).toBe(true) // the first connection only finds out what the document is, and creates it
    expect(made.at(-1)!.create).toBe(false)
    expect(made.at(-1)!.methods()).toContain('slides')
    expect(session.state.status).toBe('open')
    expect(session.state.app).toBe('creates')
  })

  it('remembers that the document was made by this very opening, so that the person can be shown its recovery key', async () => {
    const { factory } = links({ ...welcome('creates'), created: true }, true)
    const session = await openSession(factory)
    expect(session.justCreated).toBe(true)
  })

  it('says when the server has answered, before the document is loaded (an import has been read by then)', async () => {
    const { factory } = links(welcome('computes'), true)
    const order: string[] = []
    const opening = openSession(factory, {}, () => order.push('answered'))
    order.push('waiting')
    await opening
    expect(order).toEqual(['waiting', 'answered'])
  })

  it('does not say so for a document that was there before', async () => {
    const { factory } = links(welcome('creates'), false)
    expect((await openSession(factory)).justCreated).toBe(false)
  })

  it('opens a table in a table session', async () => {
    const { made, factory } = links(welcome('computes'), false)
    const session = await openSession(factory)
    expect(session).toBeInstanceOf(Session)
    expect(isSlides(session)).toBe(false)
    expect(made.at(-1)!.methods()).toContain('sheets')
  })

  it('reconnects with a new connection that does not try to create the document again', async () => {
    const { made, factory } = links(welcome('creates'), true)
    const session = (await openSession(factory, { retryDelays: [1] })) as SlideSession
    const before = made.length
    for (const closed of made.at(-1)!.closers) closed(1006, false)
    await session.settled()
    expect(made).toHaveLength(before + 1)
    expect(made.at(-1)!.create).toBe(false)
    expect(session.state.status).toBe('open')
  })

  it('passes on a refused connection as it is', async () => {
    const refused = connection(welcome('creates'), false)
    refused.connect = async () => {
      throw new ProtocolError('unauthorized', 'no')
    }
    await expect(openSession(() => refused)).rejects.toMatchObject({ code: 'unauthorized' })
  })

  it('carries the server address options were given through to the session (E3.11)', async () => {
    const { factory } = links(welcome('computes'), false)
    const session = await openSession(factory, { host: 'demo.claudiaoffice.de:8420' })
    expect(session.state.host).toBe('demo.claudiaoffice.de:8420')
  })
})

describe('appOfServer', () => {
  // Three servers started side by side all greeted their visitors as computes: this page read the app off the
  // first listed document, so an empty server showed whatever the fallback was, whichever app it served (UX-10).
  it('believes the server about the app it serves, even with no documents yet', () => {
    expect(appOfServer({ app: 'creates', documents: [] })).toBe('creates')
    expect(appOfServer({ app: 'composes', documents: [] })).toBe('composes')
  })
  it('prefers what the server says to what a document says', () => {
    expect(appOfServer({ app: 'creates', documents: [{ app: 'computes' }] })).toBe('creates')
  })
  it('falls back to a listed document for a server that does not say so', () => {
    expect(appOfServer({ documents: [{ app: 'composes' }] })).toBe('composes')
  })
  // A claudia device lists no documents at /api/docs (#1138), so the address is all that names its app: the start
  // page at ?app=composes greeted everybody as computes (Taiga #1203).
  it('takes the app the address names when neither the server nor a document says one', () => {
    expect(appOfServer(null, 'composes')).toBe('composes')
    expect(appOfServer({ app: '', documents: [] }, 'creates')).toBe('creates')
  })
  it('believes the server and its documents before the address', () => {
    expect(appOfServer({ app: 'creates', documents: [] }, 'composes')).toBe('creates')
    expect(appOfServer({ documents: [{ app: 'computes' }] }, 'composes')).toBe('computes')
  })
  it('is claudia in general when nothing says anything', () => {
    expect(appOfServer({ app: '', documents: [] })).toBe('claudia')
    expect(appOfServer(null)).toBe('claudia')
    expect(appOfServer(undefined)).toBe('claudia')
  })
})

describe('fetchDocsListing', () => {
  it('returns the app and documents on a normal answer', async () => {
    const listing = await fetchDocsListing(
      'http://example.test',
      fakeFetch(200, { app: 'creates', documents: [{ id: 'd1', app: 'creates', modified: '2026-11-09T00:00:00Z', online: 1 }] }),
    )
    expect(listing).toEqual({ app: 'creates', apps: ['creates'], documents: [{ id: 'd1', app: 'creates', modified: '2026-11-09T00:00:00Z', online: 1 }], madeByOlderVersion: [] })
  })

  it('treats a missing app as blank, not a crash, same as appOfServer falls back for it', async () => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(200, { documents: [] }))
    expect(listing).toEqual({ app: '', apps: [], documents: [], madeByOlderVersion: [] })
  })

  // UX-12: this used to be the one status this function's caller special-cased; every other answer, including a
  // refusal, was treated as success and `documents` was assigned straight from the (missing) `documents` field.
  it('gives the listed-documents message on a 404, as before', async () => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(404))
    expect(listing).toEqual({ error: 'This server does not list its documents. Type the name of yours.' })
  })

  // UX-12 itself: a server with an access secret correctly refuses GET /api/docs with a 401 and a `detail` message
  // (claudia_server.app's own wording). The old code fell into the success branch for this, set `documents.value`
  // to `undefined` (the 401 body has no `documents` key) and the Open dialog crashed reading `.length` off it.
  it('surfaces the server\'s own reason instead of crashing, on a 401 needing the access secret', async () => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(401, { detail: 'this server needs its access secret' }))
    expect(listing).toEqual({ error: 'this server needs its access secret' })
  })

  it('falls back to a generic message when an error response carries no usable detail', async () => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(500, {}))
    expect(listing).toEqual({ error: 'The server answered with an error (500).' })
  })

  it('does not trust a 200 that has no documents array, rather than assigning it anyway', async () => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(200, { app: 'creates' }))
    expect(listing).toEqual({ error: 'The server did not answer with a document list.' })
  })

  it('reports a network failure as before', async () => {
    const failing = (async () => {
      throw new Error('offline')
    }) as unknown as typeof fetch
    const listing = await fetchDocsListing('http://example.test', failing)
    expect(listing).toEqual({ error: 'The server cannot be reached.' })
  })
})

describe('filterListed', () => {
  const docs = [
    { id: 'Budget-2027', app: 'computes' },
    { id: 'Brief-an-Mütter', app: 'composes' },
    { id: 'budget-notes', app: 'composes' },
  ]
  it('matches every word of the query in the id, case and accents ignored', () => {
    expect(filterListed(docs, 'BUDGET').map((d) => d.id)).toEqual(['Budget-2027', 'budget-notes'])
    expect(filterListed(docs, 'mutter brief').map((d) => d.id)).toEqual(['Brief-an-Mütter'])
    expect(filterListed(docs, '').length).toBe(3)
  })
  it('narrows to one app when asked', () => {
    expect(filterListed(docs, 'budget', 'composes').map((d) => d.id)).toEqual(['budget-notes'])
  })
})

/** An XMLHttpRequest that a test drives: progress, then an answer (or a failure). */
class FakeXhr {
  static last: FakeXhr | null = null
  method = ''
  url = ''
  headers: Record<string, string> = {}
  body: unknown = null
  status = 0
  responseText = ''
  aborted = false
  upload: { onprogress: ((e: { loaded: number; total: number; lengthComputable: boolean }) => void) | null } = { onprogress: null }
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  onabort: (() => void) | null = null
  constructor() {
    FakeXhr.last = this
  }
  open(method: string, url: string) {
    this.method = method
    this.url = url
  }
  setRequestHeader(name: string, value: string) {
    this.headers[name.toLowerCase()] = value
  }
  send(body: unknown) {
    this.body = body
  }
  abort() {
    this.aborted = true
    this.onabort?.()
  }
  progress(loaded: number, total: number) {
    this.upload.onprogress?.({ loaded, total, lengthComputable: true })
  }
  answer(status: number, body: unknown) {
    this.status = status
    this.responseText = JSON.stringify(body)
    this.onload?.()
  }
}
const makeXhr = () => new FakeXhr() as unknown as XMLHttpRequest

describe('sendFile and placeUpload', () => {
  const file = Object.assign(new Blob(['PK']), { name: 'Budget 2026.xlsx' })
  it('sends the bytes with the name percent-encoded, tells how far it is, and answers what the server says', async () => {
    const seen: number[] = []
    const sending: Upload = sendFile('http://h', file, (fraction) => seen.push(fraction), makeXhr)
    const xhr = FakeXhr.last!
    expect([xhr.method, xhr.url, xhr.headers['x-claudia-name']]).toEqual(['POST', 'http://h/api/uploads', 'Budget%202026.xlsx'])
    expect(xhr.body).toBe(file)
    xhr.progress(1, 4)
    xhr.progress(4, 4)
    xhr.answer(200, { upload: 't', format: 'xlsx', app: 'computes' })
    expect(await sending.done).toMatchObject({ upload: 't', format: 'xlsx' })
    expect(seen).toEqual([0.25, 1])
  })
  it('says why a file is refused, or that the server is not there', async () => {
    const refusal = async (status: number, body: unknown = {}) => {
      const sending = sendFile('http://h', file, () => {}, makeXhr)
      FakeXhr.last!.answer(status, body)
      return sending.done
    }
    expect(await refusal(415)).toEqual({ error: 'This is not a file Claudia can open.' })
    expect(await refusal(413)).toEqual({ error: 'The file is too large for this server.' })
    expect(await refusal(400, { detail: 'too many files at once' })).toEqual({ error: 'too many files at once' })
    const lost = sendFile('http://h', file, () => {}, makeXhr)
    FakeXhr.last!.onerror?.()
    expect(await lost.done).toEqual({ error: 'The server cannot be reached.' })
    const conflict = (async () => new Response(JSON.stringify({ detail: 'plan is here already' }), { status: 409 })) as unknown as typeof fetch
    expect(await placeUpload('http://h', 't', conflict)).toEqual({ error: 'plan is here already' })
  })
  it('asks the server to answer in the App Language of the page (CODE-92)', async () => {
    sendFile('http://h', file, () => {}, makeXhr)
    expect(FakeXhr.last!.headers['accept-language']).toBe('en')
    let seen: Record<string, string> = {}
    const placed = (async (_url: string, init?: RequestInit) => {
      seen = (init?.headers as Record<string, string>) ?? {}
      return new Response(JSON.stringify({ app: 'computes', id: 'plan' }), { status: 200 })
    }) as unknown as typeof fetch
    await placeUpload('http://h', 't', placed)
    expect(seen['accept-language']).toBe('en')
  })
  it('stops when asked, and then answers nothing to show', async () => {
    const sending = sendFile('http://h', file, () => {}, makeXhr)
    sending.abort()
    expect(FakeXhr.last!.aborted).toBe(true)
    expect(await sending.done).toEqual({ cancelled: true })
  })
})

describe('the files a window opens (D444)', () => {
  it('offers every kind in a browser tab and only its own app\'s in a desktop window', () => {
    expect(openableFor(null)).toBe(OPENABLE)
    expect(openableFor('composes')).toBe('.docx,.odt,.claudia,.zip')
    expect(openableFor('computes')).toBe('.xlsx,.ods,.claudia,.zip')
    expect(openableFor('creates')).toBe('.pptx,.odp,.claudia,.zip')
  })

  it('tells the app of a file by its name, and not for a Claudia file, which says it inside', () => {
    expect(appOfFileName('Bericht.DOCX')).toBe('composes')
    expect(appOfFileName('budget 2026.ods')).toBe('computes')
    expect(appOfFileName('talk.pptx')).toBe('creates')
    expect(appOfFileName('mine.claudia')).toBeNull()
    expect(appOfFileName('notes.txt')).toBeNull()
  })
})

describe('what the native menu does on the start page (sheet 11)', () => {
  // CODE-94: the shell keeps Help > About on the start page's menu (the manifest's `start` actions), and the page did
  // nothing with it, so the Windows and macOS clients, which have no About dialog of their own, showed nothing.
  it('shows About, which every entry the shell keeps on that page must do something for', () => {
    expect(startPageAction('help.about')).toEqual({ kind: 'about' })
  })

  it('knows the other entries of that menu', () => {
    expect(startPageAction('file.open-file')).toEqual({ kind: 'choose-file' })
    expect(startPageAction('file.open')).toEqual({ kind: 'find-document' })
    expect(startPageAction('file.new')).toEqual({ kind: 'new-document' })
    expect(startPageAction('view.dark', 'on')).toEqual({ kind: 'dark', on: true })
    expect(startPageAction('view.dark', 'off')).toEqual({ kind: 'dark', on: false })
    expect(startPageAction('view.dark')).toEqual({ kind: 'dark', on: undefined })
    expect(startPageAction('config.language.de')).toEqual({ kind: 'language', tag: 'de' })
  })

  it('leaves what it does not know alone', () => {
    expect(startPageAction('format.bold')).toBeNull()
  })
})

describe('appOfAddress', () => {
  // The key risk of E3.12 in a browser tab: `./start.sh composes` opens `?app=composes`, and the page must know it (D1681).
  it.each(['composes', 'computes', 'creates'])('[must not break: E3.12] reads %s from the address', (app) => {
    expect(appOfAddress(`?app=${app}`)).toBe(app)
    expect(appOfAddress(`?x=1&app=${app}`)).toBe(app)
  })

  it('has no app for an address without one, with an empty one or with one that does not exist', () => {
    for (const search of ['', '?', '?app=', '?app=writes', '?app=Composes', '?apps=composes']) expect(appOfAddress(search)).toBe('')
  })
})

// A claudia device (D3099) names its documents and tells the time in seconds; the page works with ISO dates throughout.
describe('fetchDocsListing of a claudia device', () => {
  it('keeps the names and turns the seconds into a date', async () => {
    const listing = await fetchDocsListing(
      'http://example.test',
      fakeFetch(200, { app: 'composes', apps: ['composes'], documents: [{ id: 'a-1', app: 'composes', name: 'Thesis', modified: 1_798_000_000, online: 0 }] }),
    )
    expect(listing).toEqual({
      app: 'composes',
      apps: ['composes'],
      documents: [{ id: 'a-1', app: 'composes', name: 'Thesis', modified: '2026-12-23T04:26:40.000Z', online: 0 }],
      madeByOlderVersion: [],
    })
  })

  // The time is another device's to say, and its clock may be far off: the list must still show.
  it.each([null, 1e18, -1e18])('leaves out a time that is not known or no date: %s', async (modified) => {
    const listing = await fetchDocsListing('http://example.test', fakeFetch(200, { app: 'composes', documents: [{ id: 'a-1', app: 'composes', name: '', modified }] }))
    expect(listing).toMatchObject({ documents: [{ id: 'a-1', modified: '' }] })
  })

  it('finds a document by its name', () => {
    const documents = [{ id: 'a-1', app: 'composes', name: 'Thesis' }, { id: 'b-1', app: 'composes', name: 'Letter' }]
    expect(filterListed(documents, 'thes').map((d) => d.id)).toEqual(['a-1'])
  })
})
