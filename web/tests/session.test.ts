import { describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import { chartRange, Session } from '~/lib/session'
import { TextSession } from '~/lib/text-session'
import { FakeServer } from './support/fake-server'

const ASSET = { id: 'a'.repeat(64), format: 'gif', width: 20, height: 10, animated: false, data: 'AA==', first_frame: null }
const IMPORT = { asset: ASSET.id, alt: 'a chart', imported_by: 'ann', imported_at: '2026-11-07T10:00:00.000Z', source: 'disk', source_name: 'chart.gif', source_path: '/Users/ann/chart.gif' }
// An object as the server sends it (E10.16, D177): the shared body's fields flat, the anchor nested — the same
// shape in all three apps, only `anchor` differing (here a cell of a sheet).
const image = (id: string, extra: object = {}) => ({
  id,
  kind: 'image',
  w: 400,
  h: 200,
  style: 'plain-image',
  paragraph: null,
  ref: ASSET.id,
  imported: IMPORT,
  rotation: 0,
  snap: true,
  anchor: { kind: 'cell', holder: 's1', row: 0, col: 0 },
  ...extra,
})

const WELCOME: Welcome = {
  user: 'ann',
  role: 'owner',
  doc: 'plan',
  app: 'computes',
  branch: 'main',
  revision: 'main:3',
  id: 1,
  color: '#e6194b',
  people: [{ id: 9, user: 'ai', color: '#5b4bc4' }],
  presence: [],
  checkpoints: [],
  limits: { max_text: 32767 },
  branches: [{ name: 'main', head: 'main:3', active: true, forked_from: null }],
  proposal: null,
  returned: null,
}

function server(link: FakeServer) {
  const cells: Record<string, any> = { '0,0': { t: 'text', v: 'Item' }, '1,1': { t: 'int', v: 40 } }
  link.handlers = {
    sheets: () => [{ id: 's1', name: 'Budget', rows: 2, cols: 2 }],
    images: () => [],
    // A workbook has styles and a palette of its own since E9.7/D200: its floating objects are drawn from them.
    styles: () => [
      {
        id: 'plain-shape',
        name: 'Plain shape',
        purpose: '',
        based_on: null,
        css: { fill: '@accent/14' },
        computed: { fill: '@accent/14' },
        resolved: { fill: 'rgba(91, 75, 196, 0.14)' },
        to_name: false,
        kind: 'outline',
      },
    ],
    style_model: () => STYLE_MODEL,
    palette: () => ({
      type: 'palette',
      roles: [{ id: 'accent', name: 'Accent', purpose: 'the one thing to notice', colour: '#5B4BC4' }],
      readings: [],
    }),
    objects: (p: any) => ({ revision: 'main:3', sheet: p.sheet, objects: [] }),
    log: () => [{ revision: 'main:3', author: 'ben', origin: 'do', time: 't', label: 'Edit cell', summary: 'B2 = 40', of: null }],
    chat_log: () => [{ number: 1, author: 'ben', to: '', text: 'hi', time: 't', at: null }],
    checkpoints: () => [],
    history: () => ({ can_undo: true, can_redo: false, undo_label: 'Edit cell', redo_label: '' }),
    branches: () => [{ name: 'main', head: 'main:3', active: true, forked_from: null }],
    restore_policy: () => ({ policy: 'consensus' }),
    cells: (p: any) => ({
      revision: 'main:3',
      cells: Object.entries(cells)
        .map(([k, v]) => [...k.split(',').map(Number), v] as [number, number, any])
        .filter(([r, c]) => r >= p.row0 && r <= p.row1 && c >= p.col0 && c <= p.col1),
    }),
    set_cells: () => ({ revision: 'main:4' }),
    undo: () => ({ applied: true, revision: 'main:5' }),
    presence: () => ({}),
    lock: () => ({}),
    unlock: () => ({}),
    chat: () => ({}),
    peek_branch: ({ branch }: any) => ({ branch, revision: 'main:3', app: 'computes', state_schema: 1, state: {} }),
    propose_restore: () => ({ applied: true, proposal: null }),
    propose_switch: () => ({ applied: true, proposal: null }),
    answer_restore: () => ({ resolved: 'agreed' }),
    withdraw_restore: () => ({}),
    discard_side_history: () => ({ discarded: [] }),
    set_restore_policy: ({ policy }: any) => ({ policy }),
    ping: () => ({ revision: 'main:3', branch: 'main' }),
    sizes: () => ({ revision: 'main:3', rows: [[3, 52]], cols: [] }),
    resize_lines: () => ({ revision: 'main:4' }),
    charts: () => [],
    charts: () => [],
    names: () => ({ revision: 'main:3', names: [] }),
    pivots: () => ({ revision: 'main:3', pivots: [] }),
    random_state: () => ({ revision: 'main:3', seed: 0, draw: 0 }),
  }
}

function memoryStorage() {
  const map = new Map<string, string>()
  return { getItem: (k: string) => map.get(k) ?? null, setItem: (k: string, v: string) => void map.set(k, v) }
}

async function opened(options: { storage?: ReturnType<typeof memoryStorage>; doc?: string } = {}) {
  const link = new FakeServer('computes', { welcome: WELCOME })
  server(link)
  if (options.doc) link.welcome = { ...WELCOME, doc: options.doc }
  const links = [link]
  const session = new Session(() => links.shift() ?? link, { retryDelays: [0], storage: options.storage ?? memoryStorage() })
  await session.open()
  return { link, session }
}

describe('opening', () => {
  it('connects and loads what the screen needs', async () => {
    const { session, link } = await opened()
    const s = session.state
    expect(s.status).toBe('open')
    expect(s.me).toMatchObject({ user: 'ann', role: 'owner', color: '#e6194b' })
    expect(s.people.map((p) => p.user)).toEqual(['ai'])
    expect(s.sheets.map((x) => x.name)).toEqual(['Budget'])
    expect(s.activeSheet).toBe('s1')
    expect(s.entries[0]).toMatchObject({ author: 'ben', summary: 'B2 = 40' })
    expect(s.chat.map((m) => m.text)).toEqual(['hi'])
    expect(s.canUndo).toBe(true)
    expect(s.revision).toBe('main:3')
    expect(link.count('sheets')).toBe(1)
  })

  it('asks a viewer for no history and no chat, which the server keeps from her (D1261)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.welcome = { ...WELCOME, user: 'vera', role: 'viewer' }
    for (const refused of ['log', 'chat_log', 'checkpoints', 'history', 'branches', 'restore_policy']) {
      link.handlers[refused] = () => {
        throw new ProtocolError('forbidden', `${refused} is for editors`)
      }
    }
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    const s = session.state
    expect(s.status).toBe('open')
    expect(s.sheets.map((x) => x.name)).toEqual(['Budget'])
    expect([s.entries, s.chat, s.checkpoints, s.branches]).toEqual([[], [], [], []])
    expect([s.canUndo, s.canRedo]).toEqual([false, false])
    for (const method of ['log', 'chat_log', 'checkpoints', 'history', 'branches', 'restore_policy']) expect(link.count(method)).toBe(0)
  })

  it('follows the revision of a viewer\'s document from the commands it is told of, which carry the revision alone', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.welcome = { ...WELCOME, user: 'vera', role: 'viewer', revision: 'main:3' }
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.state.revision).toBe('main:3')
    link.push('command', { type: 'command', revision: 'main:4' })
    expect(session.state.revision).toBe('main:4')
    expect(session.state.entries).toEqual([])
  })

  it('lists no half a step when a command comes without what the history shows of it (E3.2)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    const before = session.state.entries.length
    link.push('command', { type: 'command', revision: 'main:9' })
    expect(session.state.revision).toBe('main:9')
    expect(session.state.entries).toHaveLength(before)
  })

  it('reports a refused handshake and stays closed', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    link.failConnect = new ProtocolError('unauthorized', 'missing or wrong credentials')
    const session = new Session(() => link)
    await expect(session.open()).rejects.toMatchObject({ code: 'unauthorized' })
    expect(session.state.status).toBe('closed')
  })
})

describe('host', () => {
  it('is blank when nothing was asked to connect to a particular server', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const session = new Session(() => link)
    await session.open()
    expect(session.state.host).toBe('')
  })

  it('carries the server address the caller connected to (E3.11, "knowing which server you\'re on")', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const session = new Session(() => link, { host: 'demo.claudiaoffice.de:8420' })
    await session.open()
    expect(session.state.host).toBe('demo.claudiaoffice.de:8420')
  })
})

describe('ping', () => {
  it('is null before anything has connected', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const session = new Session(() => link)
    expect(await session.ping()).toBeNull()
  })

  it('is a non-negative round-trip time once open', async () => {
    const { session } = await opened()
    const ms = await session.ping()
    expect(ms).not.toBeNull()
    expect(ms).toBeGreaterThanOrEqual(0)
  })

  it('is null if the request fails', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.without('ping')
    const session = new Session(() => link)
    await session.open()
    expect(await session.ping()).toBeNull()
  })
})

describe('cells', () => {
  it('loads a window once and serves it from memory', async () => {
    const { session, link } = await opened()
    await session.ensure('s1', 0, 10, 0, 5)
    await session.ensure('s1', 0, 10, 0, 5)
    expect(link.count('cells')).toBe(1)
    expect(session.cell('s1', 0, 0)).toEqual({ t: 'text', v: 'Item' })
    expect(session.cell('s1', 1, 1)).toEqual({ t: 'int', v: 40 })
    expect(session.cell('s1', 5, 5)).toBeNull()
  })

  it('follows cell events, also for empty cells', async () => {
    const { session, link } = await opened()
    await session.ensure('s1', 0, 10, 0, 5)
    link.push('cells', { sheet: 's1', positions: [[0, 0]], cells: [[0, 0, { t: 'text', v: 'Thing' }], [1, 1, null]] })
    expect(session.cell('s1', 0, 0)).toEqual({ t: 'text', v: 'Thing' })
    expect(session.cell('s1', 1, 1)).toBeNull()
  })

  // E11.6 (debt review 2026-12-06, Q5): the grid used to drop a failed load without a word, so the cells stayed blank
  // and nothing said why. Now the person is told once; scrolling, which loads again, does not repeat it.
  it('tells the person once when what is in view cannot be loaded', async () => {
    const { session, link } = await opened()
    link.on('cell_styles', { revision: 'main:3', ranges: [] }) // only the cells fail
    link.on('cells', () => {
      throw new ProtocolError('internal', 'the cells are not there')
    })
    await session.loadView('s1', 0, 10, 0, 5)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'Part of the sheet could not be loaded. Scroll to try again.' })
    session.state.notice = null
    await session.loadView('s1', 0, 10, 0, 5)
    expect(session.state.notice).toBeNull()
  })

  it('tells again after a load worked in between', async () => {
    const { session, link } = await opened()
    link.on('cell_styles', { revision: 'main:3', ranges: [] })
    let fail = true
    const cells = link.handlers.cells!
    link.on('cells', (params: unknown) => {
      if (fail) throw new ProtocolError('internal', 'the cells are not there')
      return cells(params)
    })
    await session.loadView('s1', 0, 10, 0, 5)
    session.state.notice = null
    fail = false
    await session.loadView('s1', 0, 10, 0, 5)
    fail = true
    await session.loadView('s1', 5000, 5010, 0, 5) // another chunk, not loaded yet
    expect(session.state.notice?.text).toBe('Part of the sheet could not be loaded. Scroll to try again.')
  })

  it('says nothing about a failed load while the connection is not open: the window says that already', async () => {
    const { session, link } = await opened()
    link.on('cell_styles', { revision: 'main:3', ranges: [] }) // only the cells fail
    link.on('cells', () => {
      throw new ProtocolError('internal', 'the cells are not there')
    })
    session.state.status = 'reconnecting'
    await session.loadView('s1', 0, 10, 0, 5)
    expect(session.state.notice).toBeNull()
  })

  it('reloads the window when rows or columns moved', async () => {
    const { session, link } = await opened()
    await session.ensure('s1', 0, 10, 0, 5)
    const before = session.state.generation
    link.push('structure', { sheet: 's1', axis: 'row', insert: true, at: 0, count: 1 })
    expect(session.state.generation).toBe(before + 1)
    await session.ensure('s1', 0, 10, 0, 5)
    expect(link.count('cells')).toBe(2)
  })
})

describe('cell styles (E6.13, D307, D317)', () => {
  const INPUT = { slot: 'box', layer: 'range', area: [1, 1, 2, 3], style: 'input' }
  function styled(link: FakeServer) {
    link.handlers.cell_styles = () => ({ revision: 'main:3', ranges: [INPUT, { ...INPUT, slot: 'words' }] })
    link.handlers.style_uses = () => ({ uses: { input: 2 } })
    link.handlers.apply_style = () => ({ revision: 'main:4' })
    link.handlers.deviate = () => ({ style: 'input-changed', name: 'Input (changed)', revision: 'main:4' })
    link.handlers.clear_cell_style = () => ({ revision: 'main:4' })
  }

  it('loads a sheet’s style ranges once, all of them: a range is one entry however many cells it covers', async () => {
    const { session, link } = await opened()
    styled(link)
    await session.ensureCellStyles('s1')
    await session.ensureCellStyles('s1')
    expect(link.count('cell_styles')).toBe(1)
    expect(link.last('cell_styles')).toEqual({ sheet: 's1', row0: 0, row1: 1_048_575, col0: 0, col1: 16_383 })
    expect(session.cellStyles('s1').map((r) => r.slot)).toEqual(['box', 'words'])
    expect(session.cellStyles('s2')).toEqual([])
  })

  it('loads them again when they changed, and forgets them when rows or columns moved', async () => {
    const { session, link } = await opened()
    styled(link)
    await session.ensureCellStyles('s1')
    link.push('cell_styles', { sheet: 's1', area: [0, 0, 0, 0] })
    await session.settled()
    expect(link.count('cell_styles')).toBe(2)
    link.push('structure', { sheet: 's1', axis: 'row', insert: true, at: 0, count: 1 })
    expect(session.cellStyles('s1')).toEqual([])
    await session.ensureCellStyles('s1')
    expect(link.count('cell_styles')).toBe(3)
  })

  it('does not load a sheet nobody has looked at when its styles change', async () => {
    const { session, link } = await opened()
    styled(link)
    link.push('cell_styles', { sheet: 's1', area: [0, 0, 0, 0] })
    await session.settled()
    expect(link.count('cell_styles')).toBe(0)
  })

  it('counts the uses of every style from the server, and again when styles, cells or objects change', async () => {
    const { session, link } = await opened()
    styled(link)
    await session.refreshUses()
    expect(session.state.styleUses).toEqual({ input: 2 })
    const before = link.count('style_uses')
    for (const event of ['cell_styles', 'objects', 'styles']) link.push(event, event === 'objects' ? { changed: [], removed: [], order: [], holder: 's1' } : { sheet: 's1', area: [0, 0, 0, 0], styles: [] })
    await session.settled()
    expect(link.count('style_uses')).toBe(before + 3)
  })

  it('styles cells in both slots, deviates them, and clears them, against the revision it is looking at', async () => {
    const { session, link } = await opened()
    styled(link)
    const cells = { sheet: 's1', range: [1, 1, 2, 3] as [number, number, number, number] }
    expect(await session.applyStyle([cells], 'input')).toBe(true)
    expect(link.last('apply_style')).toEqual({ targets: [cells], style: 'input', slot: undefined, base: 'main:3' })
    expect(await session.deviateStyle('input', [cells], 'box', { set: { 'background-color': '@attention/14' } })).toBe(true)
    expect(link.last('deviate')).toMatchObject({ parent: 'input', targets: [cells], slot: 'box', set: { 'background-color': '@attention/14' } })
    expect(await session.clearCellStyle('s1', [1, 1, 2, 3])).toBe(true)
    expect(link.last('clear_cell_style')).toEqual({ sheet: 's1', range: [1, 1, 2, 3], slot: undefined, base: 'main:3' })
  })
})

describe('floating objects (images, E6.17)', () => {
  it('loads the decoded pictures and the objects of every sheet, on top of the cells', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.images = () => [ASSET]
    link.handlers.objects = ({ sheet }: any) => ({ revision: 'main:3', sheet, objects: sheet === 's1' ? [image('i1')] : [] })
    const session = new Session(() => link)
    await session.open()
    expect(session.state.images[ASSET.id]).toEqual(ASSET)
    expect(session.sheetObjects('s1').map((o) => o.id)).toEqual(['i1'])
    const o = session.sheetObjects('s1')[0]!
    expect(o.ref).toBe(ASSET.id)
    expect(o.imported).toEqual(IMPORT)
  })

  it('follows the stacking order the server sends, and takes objects away', async () => {
    const { link, session } = await opened()
    // the server sends the stack front first (D1740); the sheet paints it back to front, the one in front last
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [image('a'), image('b')], removed: [], order: ['b', 'a'] })
    expect(session.sheetObjects('s1').map((o) => o.id)).toEqual(['a', 'b'])
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [image('a', { anchor: { kind: 'cell', holder: 's1', row: 3, col: 2 } })], removed: [], order: ['b', 'a'] })
    expect(session.sheetObjects('s1')[0]?.anchor).toMatchObject({ row: 3, col: 2 })
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [], removed: ['a'], order: ['b'] })
    expect(session.sheetObjects('s1').map((o) => o.id)).toEqual(['b'])
    expect(session.state.objects.a).toBeUndefined()
  })

  it('learns and forgets decoded pictures', async () => {
    const { link, session } = await opened()
    link.push('image', { type: 'image', id: ASSET.id, asset: ASSET })
    expect(session.state.images[ASSET.id]!.width).toBe(20)
    link.push('image', { type: 'image', id: ASSET.id, asset: null })
    expect(session.state.images[ASSET.id]).toBeUndefined()
  })

  it('asks the server to size a picture from a file, and only then (D1332)', async () => {
    const { link, session } = await opened()
    link.handlers.add_image = () => ({ object: 'i1', revision: 'main:4' })
    await session.addImage({ data: 'AA==', alt: 'a dot', sourceName: 'dot.png', sourcePath: null, fit: true }, { row: 2, col: 1, w: 20, h: 20 })
    expect(link.last('add_image')).toMatchObject({ fit: true })
    await session.addImage({ data: 'AA==', alt: 'a dot', sourceName: 'dot.png', sourcePath: null }, { row: 2, col: 1, w: 20, h: 20 })
    expect(link.last('add_image')).not.toHaveProperty('fit')
  })

  it('imports a picture, anchored to a cell with a fixed pixel size', async () => {
    const { link, session } = await opened()
    link.handlers.add_image = () => ({ object: 'i1', revision: 'main:4' })
    const id = await session.addImage({ data: 'AA==', alt: 'a chart', sourceName: 'chart.gif', sourcePath: null }, { row: 2, col: 1, w: 400, h: 200 })
    expect(id).toBe('i1')
    expect(link.last('add_image')).toEqual({
      sheet: 's1',
      data: 'AA==',
      alt: 'a chart',
      source_name: 'chart.gif',
      source_path: null,
      row: 2,
      col: 1,
      w: 400,
      h: 200,
      base: 'main:3',
    })
  })

  it('imports a decorative picture with the mark and no words (BITV 1.1.1)', async () => {
    const { link, session } = await opened()
    link.handlers.add_image = () => ({ object: 'i1', revision: 'main:4' })
    await session.addImage({ data: 'AA==', alt: '', sourceName: 'rule.gif', sourcePath: null, decorative: true }, { row: 2, col: 1, w: 400, h: 200 })
    expect(link.last('add_image')).toMatchObject({ alt: '', decorative: true })
  })

  it('describes an object, trimmed, and marks one as decoration without words', async () => {
    const { link, session } = await opened()
    link.handlers.describe_object = () => ({ revision: 'main:4' })
    expect(await session.describeObject('i1', '  sales by quarter ', false)).toBe(true)
    expect(link.last('describe_object')).toEqual({ id: 'i1', description: 'sales by quarter', decorative: false, base: 'main:3' })
    await session.describeObject('i1', 'left over', true)
    expect(link.last('describe_object')).toEqual({ id: 'i1', description: '', decorative: true, base: 'main:3' })
  })

  it('says why importing a picture failed, without touching the objects', async () => {
    const { link, session } = await opened()
    link.handlers.add_image = () => {
      throw new ProtocolError('command_error', 'this document does not look like a picture the browser can show')
    }
    const id = await session.addImage({ data: 'not base64', alt: 'x', sourceName: 'x.bin', sourcePath: null }, { row: 0, col: 0, w: 10, h: 10 })
    expect(id).toBeNull()
    expect(session.state.notice?.text).toContain('picture')
  })

  it('moves an object to a new anchor cell; its size is never part of the request', async () => {
    const { link, session } = await opened()
    link.handlers.move_object = () => ({ revision: 'main:4' })
    expect(await session.moveObject('i1', 5, 6)).toBe(true)
    expect(link.last('move_object')).toEqual({ id: 'i1', row: 5, col: 6, base: 'main:3' })
  })

  it('removes an object', async () => {
    const { link, session } = await opened()
    link.handlers.remove_object = () => ({ revision: 'main:4' })
    expect(await session.removeObject('i1')).toBe(true)
    expect(link.last('remove_object')).toEqual({ id: 'i1', base: 'main:3' })
  })

  it('a colleague holding the sheet open refuses the move and the person is told', async () => {
    const { session, link } = await opened()
    link.handlers.move_object = () => {
      throw new ProtocolError('conflict', 'the document changed under you')
    }
    expect(await session.moveObject('i1', 1, 1)).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'the document changed under you' })
  })
})

describe('selecting a floating object locks it, as in creates (D1223)', () => {
  const count = (link: FakeServer, method: string) => link.count(method)
  async function withPicture() {
    const opened_ = await opened()
    opened_.link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [image('i1')], removed: [], order: ['i1'] })
    return opened_
  }
  it('locks the selected object of a sheet, and unlocks it back to the cells', async () => {
    const { link, session } = await withPicture()
    await session.show('s1', 2, 1)
    expect(await session.lockObject('i1')).toBe(true)
    expect(link.last('lock').regions).toEqual([{ kind: 'objects', holder: 's1', ids: ['i1'] }])
    expect(await session.lockObject(null)).toBe(true)
    expect(count(link, 'unlock')).toBe(1)
    expect(link.last('presence').regions).toEqual([{ kind: 'cells', range: { first: { row: 2, col: 1, sheet: 's1' }, last: { row: 2, col: 1, sheet: 's1' } } }])
  })
  it('shows nothing, not the cells of a sheet, when it lets go of an object on a slide', async () => {
    const { link, session } = await withPicture()
    await session.show('s1', 2, 1)
    link.handlers.slides = () => [{ id: 'p1', objects: 0 }]
    link.push('slides', { type: 'slides' })
    await session.settled()
    await session.showSlide('p1')
    await session.lockObject('t1', 'p1')
    await session.lockObject(null)
    expect(link.last('presence').regions).toEqual([])
  })
  it('is refused an object a colleague has locked, and says why', async () => {
    const { link, session } = await withPicture()
    link.handlers.lock = () => {
      throw new ProtocolError('locked', 'ben is working on that')
    }
    expect(await session.lockObject('i1')).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'ben is working on that' })
  })
})

describe('row and column sizes', () => {
  it('shows every line at the default until the sizes are loaded', async () => {
    const { session } = await opened()
    expect(session.rowHeight('s1', 3)).toBe(26)
    expect(session.colWidth('s1', 0)).toBe(96)
  })

  it('loads a sheet’s sizes once and serves them from memory', async () => {
    const { session, link } = await opened()
    await session.ensureSizes('s1')
    await session.ensureSizes('s1')
    expect(link.count('sizes')).toBe(1)
    expect(session.rowHeight('s1', 3)).toBe(52)
    expect(session.rowHeight('s1', 4)).toBe(26) // not overridden: the default
    expect(session.colWidth('s1', 0)).toBe(96)
  })

  it('follows sizes events, including a line reset back to the default', async () => {
    const { session, link } = await opened()
    await session.ensureSizes('s1')
    link.push('sizes', { sheet: 's1', axis: 'col', sizes: [[0, 144]] })
    expect(session.colWidth('s1', 0)).toBe(144)
    link.push('sizes', { sheet: 's1', axis: 'row', sizes: [[3, null]] })
    expect(session.rowHeight('s1', 3)).toBe(26)
  })

  it('forgets a sheet’s sizes (and reloads them) when its rows or columns were restructured', async () => {
    const { session, link } = await opened()
    await session.ensureSizes('s1')
    expect(session.rowHeight('s1', 3)).toBe(52)
    link.push('structure', { sheet: 's1', axis: 'row', insert: true, at: 0, count: 1 })
    await session.ensureSizes('s1')
    expect(link.count('sizes')).toBe(2)
  })

  it('resizes lines against the revision it is looking at', async () => {
    const { session, link } = await opened()
    await session.resizeLines('s1', 'row', [[3, 39], [4, 78]])
    const call = link.calls.find((c) => c.method === 'resize_lines')!
    expect(call.params).toEqual({ sheet: 's1', axis: 'row', sizes: [[3, 39], [4, 78]], base: 'main:3' })
  })

  it('tells the person when a colleague is in the way, and does not throw', async () => {
    const { session, link } = await opened()
    link.handlers.resize_lines = () => {
      throw new ProtocolError('conflict', 'ben resized row 4 after you')
    }
    expect(await session.resizeLines('s1', 'row', [[3, 39]])).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'ben resized row 4 after you' })
  })
})

describe('events', () => {
  it('[must not break: E5.6] keeps the history, the revision and the undo state', async () => {
    const { session, link } = await opened()
    link.push('command', { revision: 'main:4', author: 'ai', origin: 'do', time: 't2', label: 'Edit cells', summary: '3 cells in A1:A3' })
    expect(session.state.entries.at(-1)).toMatchObject({ author: 'ai', summary: '3 cells in A1:A3' })
    expect(session.state.revision).toBe('main:4')
    link.push('command', { revision: 'main:4', author: 'ai', origin: 'do', time: 't2', label: 'x', summary: 'again' })
    expect(session.state.entries.filter((e) => e.revision === 'main:4')).toHaveLength(1)
    link.push('history', { author: 'ann', can_undo: false, can_redo: true, undo_label: '', redo_label: 'Edit cell' })
    expect(session.state.canUndo).toBe(false)
    expect(session.state.canRedo).toBe(true)
  })

  it('collects chat and checkpoints', async () => {
    const { session, link } = await opened()
    link.push('chat', { number: 2, author: 'ai', to: 'ann', text: 'done', time: 't', at: null })
    link.push('checkpoint', { number: 1, label: 'first', author: 'ann', marks: 'main:3' })
    expect(session.state.chat.map((m) => m.text)).toEqual(['hi', 'done'])
    expect(session.state.checkpoints.map((c) => c.label)).toEqual(['first'])
  })

  it('[must not break: E5.9] knows who is here, where they are, and who is typing', async () => {
    const { session, link } = await opened()
    link.push('joined', { id: 2, user: 'ben', color: '#3cb44b' })
    expect(session.state.people.map((p) => p.user)).toEqual(['ai', 'ben'])
    const region = { kind: 'cells', range: { first: { row: 2, col: 1, sheet: 's1' }, last: { row: 2, col: 1, sheet: 's1' } } }
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [region], locked: true } })
    expect(session.state.presence.ben).toMatchObject({ locked: true })
    expect(session.state.presence.ben!.regions).toEqual([region])
    link.push('ephemeral', { kind: 'typing', sender: 'ai', data: { on: true } })
    expect(session.state.typing).toEqual(['ai'])
    link.push('ephemeral', { kind: 'typing', sender: 'ai', data: { on: false } })
    expect(session.state.typing).toEqual([])
    link.push('left', { id: 2, user: 'ben' })
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [], gone: true } })
    expect(session.state.people.map((p) => p.user)).toEqual(['ai'])
    expect(session.state.presence.ben).toBeUndefined()
  })

  it('reloads everything when the document changed branch or was rebuilt', async () => {
    for (const name of ['branch', 'rebuilt', 'redacted']) {
      const { session, link } = await opened()
      await session.ensure('s1', 0, 10, 0, 5)
      link.push(name, {})
      await session.settled()
      expect(link.count('sheets')).toBe(2)
      expect(link.count('log')).toBe(2)
      expect(session.state.notice?.text).toMatch(name === 'redacted' ? /redacted/i : /changed/i)
    }
  })

  it('reloads the sheets when they changed', async () => {
    const { session, link } = await opened()
    link.push('tabs', {})
    await session.settled()
    expect(link.count('sheets')).toBe(2)
  })
})

describe('doing things', () => {
  it('types into cells against the revision it is looking at', async () => {
    const { session, link } = await opened()
    await session.setCells('s1', [{ row: 0, col: 0, input: 'x' }])
    const call = link.calls.find((c) => c.method === 'set_cells')!
    expect(call.params).toEqual({ sheet: 's1', cells: [{ row: 0, col: 0, input: 'x' }], base: 'main:3' })
  })

  it('tells the person when a colleague holds the cell, and does not throw', async () => {
    const { session, link } = await opened()
    link.handlers.set_cells = () => {
      throw new ProtocolError('locked', 'ben is working on B2 right now')
    }
    expect(await session.setCells('s1', [{ row: 1, col: 1, input: '1' }])).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'ben is working on B2 right now' })
  })

  it('reloads when an edit was made against a view that is gone', async () => {
    const { session, link } = await opened()
    link.handlers.set_cells = () => {
      throw new ProtocolError('stale', 'the document went back')
    }
    expect(await session.setCells('s1', [{ row: 0, col: 0, input: '1' }])).toBe(false)
    await session.settled()
    expect(link.count('sheets')).toBe(2)
    expect(session.state.notice?.text).toMatch(/not applied|changed/i)
  })

  it('explains a viewer’s refusal', async () => {
    const { session, link } = await opened()
    link.handlers.set_cells = () => {
      throw new ProtocolError('forbidden', 'set_cells needs the editor role')
    }
    await session.setCells('s1', [{ row: 0, col: 0, input: '1' }])
    expect(session.state.notice?.text).toMatch(/only look/i)
  })

  it('undoes, and says when there was nothing to undo because of a colleague', async () => {
    const { session, link } = await opened()
    expect(await session.undo()).toBe(true)
    link.handlers.undo = () => {
      throw new ProtocolError('conflict', 'ben changed B2 after you')
    }
    expect(await session.undo()).toBe(false)
    expect(session.state.notice?.text).toBe('ben changed B2 after you')
  })

  it('locks a cell while it is edited and lets go afterwards', async () => {
    const { session, link } = await opened()
    expect(await session.beginEdit('s1', 2, 1)).toBe(true)
    expect(link.calls.find((c) => c.method === 'lock')!.params.regions[0].range.first).toMatchObject({ row: 2, col: 1, sheet: 's1' })
    await session.endEdit()
    expect(link.count('unlock')).toBe(1)
    link.handlers.lock = () => {
      throw new ProtocolError('locked', 'ben is working on C3 right now')
    }
    expect(await session.beginEdit('s1', 2, 2)).toBe(false)
    expect(session.state.notice?.text).toMatch(/ben/)
  })

  it('sends chat as it is typed, with how the person wants the ai to treat it', async () => {
    const { session, link } = await opened()
    await session.say('@ai hello')
    expect(link.calls.find((c) => c.method === 'chat')!.params).toEqual({ text: '@ai hello', ai_mode: 'propose' })
  })

  it('lets the person choose act, from then on, and tells the server with every message', async () => {
    const { session, link } = await opened()
    expect(session.state.aiMode).toBe('propose')
    session.setAiMode('act')
    expect(session.state.aiMode).toBe('act')
    await session.say('@ai fill A1')
    await session.say('hello everybody')
    const sent = link.calls.filter((c) => c.method === 'chat').map((c) => c.params)
    expect(sent).toEqual([
      { text: '@ai fill A1', ai_mode: 'act' },
      { text: 'hello everybody', ai_mode: 'act' },
    ])
  })

  it('remembers the choice for this document in this browser, and not for another', async () => {
    const storage = memoryStorage()
    const first = await opened({ storage })
    first.session.setAiMode('act')
    const again = await opened({ storage })
    expect(again.session.state.aiMode).toBe('act')
    const elsewhere = await opened({ storage, doc: 'budget' })
    expect(elsewhere.session.state.aiMode).toBe('propose')
  })

  it('keeps the choice across a reconnect', async () => {
    const { session, link } = await opened()
    session.setAiMode('act')
    link.drop(1006)
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(session.state.aiMode).toBe('act')
  })
})

describe('losing the connection', () => {
  it('opens a new one and reloads', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    const links = [first, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(1006)
    expect(session.state.status).toBe('reconnecting')
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })

  it('keeps trying while the document is sealed (an editor has not opened it since the server started)', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const sealed = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    sealed.failConnect = new ProtocolError('sealed', 'this document is sealed: an owner or editor has to open it first')
    const links = [first, sealed, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(1006)
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })

  it('waits, and says so, when it is the first to ask and the document is sealed (D1262)', async () => {
    const sealed = new FakeServer('computes', { welcome: WELCOME })
    const ready = new FakeServer('computes', { welcome: WELCOME })
    server(ready)
    sealed.failConnect = new ProtocolError('sealed', 'this document is sealed: an owner or editor has to open it first')
    const links = [sealed, ready]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    const opening = session.open()
    await opening // it does not fail: it waits
    expect(session.state.status === 'waiting' || session.state.status === 'open').toBe(true)
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(ready.count('sheets')).toBe(1)
    expect(session.state.error).toBe('')
  })

  it('says in the words of the decision what a viewer who opens first waits for', async () => {
    const sealed = new FakeServer('computes', { welcome: WELCOME })
    sealed.failConnect = new ProtocolError('sealed', 'x')
    const stuck = new FakeServer('computes', { welcome: WELCOME })
    stuck.failConnect = new ProtocolError('sealed', 'x')
    const session = new Session(() => (session.state.status === 'connecting' ? sealed : stuck), { retryDelays: [20] })
    await session.open()
    expect(session.state.status).toBe('waiting')
    expect(session.state.error).toBe('An editor or owner has to open this document first. This window will open it as soon as one has.')
    session.close()
  })

  it('gives up for good on a refusal that will not change', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const refused = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    refused.failConnect = new ProtocolError('unauthorized', 'missing or wrong credentials')
    const links = [first, refused]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(1006)
    await session.settled()
    expect(session.state.status).toBe('closed')
  })

  it('loads the cells again on the new connection, even if a request was left hanging on the old one', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    first.handlers.cells = () => new Promise(() => undefined) // never answered
    const links = [first, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    void session.ensure('s1', 0, 10, 0, 5)
    first.drop(1006)
    await session.settled()
    await session.ensure('s1', 0, 10, 0, 5)
    expect(second.count('cells')).toBe(1)
    expect(session.cell('s1', 1, 1)).toEqual({ t: 'int', v: 40 })
  })

  it('says that the last edit was not saved, and connects again, when the server could not write it (D2013)', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    const links = [first, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(4507)
    expect(session.state.status).toBe('reconnecting')
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'Your last edit was not saved: the server could not write it to its disk. This window connects again.' })
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })

  it('says that the document was restarted, and connects again, when its process on the server died (D1886)', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    const links = [first, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(4512)
    expect(session.state.status).toBe('reconnecting')
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: 'The document was restarted on the server. Everything that was saved is there; your last change may not have been.' })
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })

  it('keeps trying while the document is being started again', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const restarting = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    restarting.failConnect = new ProtocolError('restarted', 'plan had to be started again: connect again')
    const links = [first, restarting, second]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(4512)
    await session.settled()
    expect(session.state.status).toBe('open')
  })

  it('tries again when the document had to be started again while it opened', async () => {
    const restarting = new FakeServer('computes', { welcome: WELCOME })
    const ready = new FakeServer('computes', { welcome: WELCOME })
    server(ready)
    restarting.failConnect = new ProtocolError('restarted', 'plan had to be started again: connect again')
    const links = [restarting, ready]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    await session.settled()
    expect(session.state.status).toBe('open')
    expect(ready.count('sheets')).toBe(1)
  })

  it('stops, and says why, when the server holds the document closed (D1886)', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const held = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    held.failConnect = new ProtocolError('held', 'this document cannot be opened right now; the administrator has been told')
    const links = [first, held]
    const session = new Session(() => links.shift()!, { retryDelays: [0] })
    await session.open()
    first.drop(4512)
    await session.settled()
    expect(session.state.status).toBe('closed')
    expect(session.state.error).toBe('this document cannot be opened right now; the administrator has been told')
    const { session: other, link } = await opened()
    link.drop(4513)
    expect(other.state.status).toBe('closed')
    expect(other.state.error).toBe('This document cannot be opened right now; the administrator has been told.')
  })

  it('does not retry when the server refused us', async () => {
    const { session, link } = await opened()
    link.drop(4401)
    expect(session.state.status).toBe('closed')
    expect(session.state.error).toMatch(/password/)
  })

  it('stays closed when we closed it ourselves', async () => {
    const { session, link } = await opened()
    session.close()
    for (const h of link.closers) h(1000, true)
    expect(session.state.status).toBe('closed')
  })
})

describe('reading what is loaded', () => {
  it('lists the filled cells of a rectangle', async () => {
    const { session } = await opened()
    await session.ensure('s1', 0, 10, 0, 5)
    expect(session.filledIn('s1', 0, 0, 5, 5).sort()).toEqual([[0, 0], [1, 1]])
    expect(session.filledIn('s1', 1, 0, 5, 0)).toEqual([])
  })
})

describe('the recovery key', () => {
  it('asks the server for a new one and hands it over', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.new_recovery_key = () => ({ recovery_key: 'ABCD-EFGH' })
    const session = new Session(() => link)
    await session.open()
    expect(await session.newRecoveryKey()).toBe('ABCD-EFGH')
    expect(session.state.notice).toBeNull()
  })

  it('gives nothing back, and says why, if the server will not make one', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.new_recovery_key = () => {
      throw new ProtocolError('forbidden', 'only the owner of a document makes a recovery key')
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.newRecoveryKey()).toBeNull()
    expect(session.state.notice?.text).toBe('You can only look at this document.')
  })

  it('stays quiet when the server simply keeps no recovery keys (that is not the person’s doing)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.new_recovery_key = () => {
      throw new ProtocolError('unavailable', 'this server does not keep recovery keys')
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.newRecoveryKey({ quiet: true })).toBeNull()
    expect(session.state.notice).toBeNull()
  })
})

describe('the Manage menu (leaving, handing over ownership, deleting, exporting)', () => {
  it('has nothing waiting to send before a checkpoint or an export: every change went out as it was made', async () => {
    const { session, link } = await opened()
    const before = link.calls.length
    await session.flush()
    expect(link.calls.length).toBe(before)
  })

  it('lists everybody, not just who is connected', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.roster = () => [
      { user: 'ann', role: 'owner' },
      { user: 'ben', role: 'editor' },
    ]
    const session = new Session(() => link)
    await session.open()
    expect(await session.account.roster()).toEqual([
      { user: 'ann', role: 'owner' },
      { user: 'ben', role: 'editor' },
    ])
  })

  it('leaves with a password, and closes for nobody but us', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.leave = () => ({ left: true })
    const session = new Session(() => link)
    await session.open()
    expect(await session.account.leave('Correct-Horse-9')).toBe(true)
    expect(session.state.status).toBe('open')
  })

  it('reports why leaving did not work', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.leave = () => {
      throw new ProtocolError('unauthorized', 'that is not your current password')
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.account.leave('wrong')).toBe(false)
    expect(session.state.notice?.text).toBe('that is not your current password')
  })

  it('changes our own password, and says why it did not in the words of the server (D448)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const asked: unknown[] = []
    link.handlers.change_password = (params: unknown) => {
      asked.push(params)
      if ((params as { old_password: string }).old_password !== 'Correct-Horse-9') {
        throw new ProtocolError('unauthorized', 'that is not your current password')
      }
      return { changed: true }
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.account.changePassword('Correct-Horse-9', 'Blue-Kettle-77')).toBe(true)
    expect(asked[0]).toEqual({ old_password: 'Correct-Horse-9', new_password: 'Blue-Kettle-77' })
    expect(await session.account.changePassword('wrong', 'Blue-Kettle-77')).toBe('that is not your current password')
    expect(session.state.notice).toBeNull() // the dialog says it, not a toast behind it
  })

  it('proposes a new owner with our own password', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.propose_owner = (p) => ({ proposed: p.name })
    const session = new Session(() => link)
    await session.open()
    expect(await session.account.proposeOwner('ben', 'Correct-Horse-9')).toBe(true)
    expect(link.calls.at(-1)).toMatchObject({ method: 'propose_owner', params: { name: 'ben', password: 'Correct-Horse-9' } })
  })

  it('accepting ownership reconnects so the new role is recognised', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    first.handlers.accept_owner = () => ({ accepted: true })
    const links = [first, second]
    const session = new Session(() => links.shift()!)
    await session.open()
    expect(await session.account.acceptOwner('Battery-Staple-7')).toBe(true)
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })


  it('exports the current content as plain data', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const exported = { format: 'claudia-export 1', app: 'computes', exported_at: 't', state_schema: 1, state: {} }
    link.handlers.export_content = () => exported
    const session = new Session(() => link)
    await session.open()
    expect(await session.exportContent()).toEqual(exported)
  })

  it('downloads the document as a sealed Claudia file, confirming it with the person\'s own password', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const file = {
      format: 'claudia',
      filename: 'plan.claudia',
      content_type: 'application/x-claudia-document',
      data: 'UEsDBA==',
      parts: ['content', 'history', 'chat'],
    }
    let asked: unknown = null
    link.handlers.download_claudia = (params) => {
      asked = params
      return file
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.downloadClaudia('Correct-Horse-9')).toEqual(file)
    expect(asked).toEqual({ password: 'Correct-Horse-9' })
  })

  it('says why a download did not work and gives no file', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.download_claudia = () => {
      throw new ProtocolError('unauthorized', 'that is not your current password')
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.downloadClaudia('wrong')).toBe(false)
  })

  it('exports the unencrypted zip, with the history only when asked for', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const asked: unknown[] = []
    const file = { format: 'claudia-unencrypted', filename: 'plan.claudia-export.zip', content_type: 'application/zip', data: 'AAAA', parts: ['content'] }
    link.handlers.export_claudia = (params) => {
      asked.push(params)
      return file
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.exportClaudia()).toEqual(file)
    await session.exportClaudia(true)
    expect(asked).toEqual([{}, { include_history: true }])
  })

  it('says why the unencrypted export was refused and gives no file', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.export_claudia = () => {
      throw new ProtocolError('forbidden', 'only an owner may export the history and the chat')
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.exportClaudia(true)).toBe(false)
    expect(session.state.notice).not.toBeNull()
  })

  it('reports a print or a PDF with its pages, and nothing the client could use to name somebody else', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.report_output = () => ({ recorded: true })
    const session = new Session(() => link)
    await session.open()
    expect(await session.reportOutput('pdf', 6)).toBe(true)
    expect(link.last('report_output')).toEqual({ kind: 'pdf', format: 'pdf', pages: 6 })
  })

  it('knows what has left the document, and hears of the next one as it happens', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const first = { kind: 'export', who: 'anna', when: '2026-11-19T14:02:00.000Z', format: 'docx', parts: ['content'], pages: null }
    link.handlers.audit_log = () => [first]
    const session = new Session(() => link)
    await session.open()
    expect(session.state.audit).toEqual([first])
    const next = { ...first, kind: 'pdf', format: 'pdf', pages: 6, who: 'tobi' }
    link.push('ephemeral', { kind: 'audit_recorded', sender: 'tobi', data: next })
    expect(session.state.audit).toEqual([first, next])
  })

  it('reads the record again after its own export or PDF, because the server tells only the other windows', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const mine = { kind: 'pdf', who: 'anna', when: '2026-11-19T14:02:00.000Z', format: 'pdf', parts: ['content'], pages: 2 }
    let rows: unknown[] = []
    link.handlers.audit_log = () => rows
    link.handlers.report_output = () => {
      rows = [mine]
      return { recorded: true }
    }
    const session = new Session(() => link)
    await session.open()
    expect(session.state.audit).toEqual([])
    expect(await session.reportOutput('pdf', 2)).toBe(true)
    expect(session.state.audit).toEqual([mine])
  })

  it('does not ask a viewer for the record, and an older server without it is no trouble', async () => {
    const viewer = new FakeServer('computes', { welcome: WELCOME })
    server(viewer)
    viewer.welcome = { ...WELCOME, role: 'viewer' }
    viewer.handlers.audit_log = () => {
      throw new Error('a viewer must not ask')
    }
    viewer.handlers.ping = () => ({ revision: 'main:3', branch: 'main' })
    const seen = new Session(() => viewer)
    await seen.open()
    expect(viewer.count('audit_log')).toBe(0)
    expect(seen.state.audit).toEqual([])
    const old = new FakeServer('computes', { welcome: WELCOME })
    server(old)
    const session = new Session(() => old)
    await session.open()
    expect(session.state.audit).toEqual([])
  })

  it('knows whether Claude is allowed, who decided, and hears of a change as it happens', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const off = { provider: 'claude', allowed: false, by: null, at: null, owners: ['ann'], history: [], answering: { provider: 'local', label: 'Qwen', remote: false, note: '' } }
    const on = { ...off, allowed: true, by: 'ann', at: '2026-11-22T09:40:00Z', history: [{ allowed: true, who: 'ann', when: '2026-11-22T09:40:00Z' }], answering: { provider: 'claude', label: 'Claude', remote: true, note: '' } }
    let current = off
    link.handlers.ai_consent = () => current
    const session = new Session(() => link)
    await session.open()
    expect(session.state.consent).toEqual(off)
    current = on
    link.push('ephemeral', { kind: 'ai_consent_changed', sender: 'ann', data: { allowed: true, by: 'ann', at: on.at } })
    await vi.waitFor(() => expect(session.state.consent).toEqual(on))
  })

  it('lets an owner allow or withdraw Claude, and takes what the server says back as the state', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const on = { provider: 'claude', allowed: true, by: 'ann', at: '2026-11-22T09:40:00Z', owners: ['ann'], history: [], answering: null }
    link.handlers.ai_consent = () => ({ ...on, allowed: false })
    link.handlers.set_ai_consent = () => on
    const session = new Session(() => link)
    await session.open()
    expect(await session.setAiConsent(true)).toBe(true)
    expect(link.last('set_ai_consent')).toEqual({ allowed: true })
    expect(session.state.consent?.allowed).toBe(true)
  })

  it('is no trouble for a server that does not know the consent', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME }).without('ai_consent')
    server(link)
    const session = new Session(() => link)
    await session.open()
    expect(session.state.consent).toBeNull()
  })

  it('exports the current content as a Word, Excel or PowerPoint file', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const exported = { format: 'xlsx', content_type: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', data: 'AAAA' }
    link.handlers.export_office = (params) => {
      expect(params).toEqual({ format: 'xlsx' })
      return exported
    }
    const session = new Session(() => link)
    await session.open()
    expect(await session.exportOffice('xlsx')).toEqual(exported)
  })

  it('asks for tracked changes only when told to, so apps without them see no new parameter', async () => {
    const link = new FakeServer('composes') // only a text takes the option: the others' `export_office` has `format` alone
    const seen: unknown[] = []
    link.handlers.export_office = (params) => {
      seen.push(params)
      return { format: 'odt', content_type: 'application/vnd.oasis.opendocument.text', data: 'AAAA' }
    }
    const session = new TextSession(() => link)
    await session.open()
    await session.exportOffice('odt', { trackedChanges: true })
    await session.exportOffice('odt', { trackedChanges: false })
    expect(seen).toEqual([{ format: 'odt', tracked_changes: true }, { format: 'odt' }])
  })

  it('asks for the descriptions as comments only when told to, and asks how many there are (A4)', async () => {
    const link = new FakeServer('composes')
    const seen: unknown[] = []
    link.handlers.export_office = (params) => {
      seen.push(params)
      return { format: 'docx', content_type: 'x', data: 'AAAA' }
    }
    link.handlers.export_choices = () => ({ descriptions: 2 })
    const session = new TextSession(() => link)
    await session.open()
    await session.exportOffice('docx', { descriptionComments: true })
    await session.exportOffice('docx')
    expect(seen).toEqual([{ format: 'docx', description_comments: true }, { format: 'docx' }])
    expect(await session.exportDescriptions()).toBe(2)
    delete link.handlers.export_choices
    expect(await session.exportDescriptions()).toBe(0) // an app or server without the option: nothing to offer
  })

  it('tells us when somebody else leaves', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'person_left', sender: 'ben', data: { user: 'ben' } })
    expect(session.state.notice?.text).toMatch(/ben left/)
  })

  it('reconnects when the ownership of the document changed under us', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    const links = [first, second]
    const session = new Session(() => links.shift()!)
    await session.open()
    first.push('ephemeral', { kind: 'owner_changed', sender: 'ben', data: { owner: 'ben' } })
    await session.settled()
    expect(session.state.notice?.text).toMatch(/ben is now the owner/)
    expect(session.state.status).toBe('open')
    expect(second.count('sheets')).toBe(1)
  })

  it('reconnects with what it may see now when its own role changed, and tells the person', async () => {
    const first = new FakeServer('computes', { welcome: WELCOME })
    const second = new FakeServer('computes', { welcome: WELCOME })
    server(first)
    server(second)
    second.welcome = { ...WELCOME, role: 'viewer' }
    const links = [first, second]
    const session = new Session(() => links.shift()!)
    await session.open()
    first.push('ephemeral', { kind: 'role_changed', sender: 'ann', data: { user: 'ann', role: 'viewer' } })
    await session.settled()
    expect(session.state.notice?.text).toMatch(/now “only look”/)
    expect(session.state.me.role).toBe('viewer')
  })

  it('only tells the person when somebody else’s role changed', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'role_changed', sender: 'ann', data: { user: 'ben', role: 'viewer' } })
    expect(session.state.notice?.text).toMatch(/ben may now “only look”/)
    expect(session.state.me.role).toBe('owner')
  })

  it('closes when the person was removed, and says so', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'person_removed', sender: 'ben', data: { user: 'ann' } })
    expect(session.state.status).toBe('closed')
    expect(session.state.notice?.text).toMatch(/no longer a person/)
  })

  it('stays open when somebody else was removed', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'person_removed', sender: 'ann', data: { user: 'ben' } })
    expect(session.state.status).toBe('open')
    expect(session.state.notice?.text).toMatch(/ben was removed/)
  })

  it('asks the server to change a role and to remove a person', async () => {
    const { session, link } = await opened()
    link.handlers.change_role = (p: any) => ({ user: p.name, role: p.role, renewed: true })
    link.handlers.remove_person = (p: any) => ({ user: p.name })
    expect(await session.account.changeRole('ben', 'viewer')).toEqual({ user: 'ben', role: 'viewer', renewed: true })
    expect(link.last('change_role')).toEqual({ name: 'ben', role: 'viewer' })
    expect(await session.account.removePerson('ben')).toBe(true)
    expect(link.last('remove_person')).toEqual({ name: 'ben' })
  })

  it('closes the session when the document was deleted out from under us', async () => {
    const { session, link } = await opened()
    link.push('ephemeral', { kind: 'document_deleted', sender: 'ann', data: {} })
    expect(session.state.status).toBe('closed')
    expect(session.state.notice?.text).toMatch(/deleted/)
  })
})

const PROPOSAL = {
  id: 1,
  kind: 'restore' as const,
  by: 'ben',
  checkpoint: 1,
  branch: null,
  label: 'checkpoint “good”',
  opened_at: 0,
  expires_at: 900,
  policy: 'consensus' as const,
  group: ['ann', 'ben'],
  agreed: ['ben'],
}

describe('branches, and restoring with consent', () => {
  it('loads the branches and the restore policy, and lets you peek at one', async () => {
    const { session, link } = await opened()
    expect(session.state.branches).toEqual([{ name: 'main', head: 'main:3', active: true, forked_from: null }])
    expect(session.state.restorePolicy).toBe('consensus')
    expect(await session.peekBranch('main')).toMatchObject({ branch: 'main', revision: 'main:3' })
    expect(link.calls.find((c) => c.method === 'peek_branch')!.params).toEqual({ branch: 'main' })
  })

  it('proposes a restore; the server may carry it out at once', async () => {
    const { session, link } = await opened()
    expect(await session.proposeRestore(1)).toBe(true)
    expect(link.calls.find((c) => c.method === 'propose_restore')!.params).toEqual({ checkpoint: 1 })
    expect(session.state.restoreProposal).toBeNull()
  })

  it('proposes switching to another branch', async () => {
    const { session, link } = await opened()
    expect(await session.proposeSwitch('restore-1')).toBe(true)
    expect(link.calls.find((c) => c.method === 'propose_switch')!.params).toEqual({ branch: 'restore-1' })
  })

  it('tracks an open proposal from the restore_proposed event', async () => {
    const { session, link } = await opened()
    link.push('restore_proposed', PROPOSAL)
    expect(session.state.restoreProposal).toEqual(PROPOSAL)
  })

  it('answers the open proposal', async () => {
    const { session, link } = await opened()
    link.push('restore_proposed', PROPOSAL)
    expect(await session.answerRestore(true)).toBe(true)
    expect(link.calls.find((c) => c.method === 'answer_restore')!.params).toEqual({ agree: true })
  })

  it('clears the proposal and tells everybody once it is agreed', async () => {
    const { session, link } = await opened()
    link.push('restore_proposed', PROPOSAL)
    link.push('restore_resolved', { outcome: 'agreed' })
    expect(session.state.restoreProposal).toBeNull()
    expect(session.state.notice).toMatchObject({ kind: 'info', text: expect.stringContaining('checkpoint “good”') })
  })

  it('warns when the proposal was declined', async () => {
    const { session, link } = await opened()
    link.push('restore_proposed', PROPOSAL)
    link.push('restore_resolved', { outcome: 'declined' })
    expect(session.state.restoreProposal).toBeNull()
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: expect.stringMatching(/declined/i) })
  })

  it('says when the proposal was withdrawn', async () => {
    const { session, link } = await opened()
    link.push('restore_proposed', PROPOSAL)
    link.push('restore_resolved', { outcome: 'withdrawn' })
    expect(session.state.notice?.text).toMatch(/withdrawn/i)
  })

  it('takes back the open proposal', async () => {
    const { session, link } = await opened()
    expect(await session.withdrawRestore()).toBe(true)
    expect(link.count('withdraw_restore')).toBe(1)
  })

  it('discards the hidden lines and reloads what the screen shows', async () => {
    const { session, link } = await opened()
    expect(await session.discardSideHistory()).toBe(true)
    await session.settled()
    expect(link.count('discard_side_history')).toBe(1)
    expect(link.count('sheets')).toBe(2)
  })

  it('sets the restore policy', async () => {
    const { session, link } = await opened()
    expect(await session.setRestorePolicy('veto')).toBe(true)
    expect(session.state.restorePolicy).toBe('veto')
    expect(link.calls.find((c) => c.method === 'set_restore_policy')!.params).toEqual({ policy: 'veto' })
  })

  it('tells a returning person what happened to the branch they were on', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.welcome = { ...link.welcome, returned: { by: 'ben', kind: 'restore', label: 'checkpoint “good”', agreed: ['ann', 'ben'] } }
    const session = new Session(() => link)
    await session.open()
    expect(session.state.notice?.text).toMatch(/ben restored to checkpoint “good”/i)
  })
})

describe('renaming a sheet (E6.24, D550)', () => {
  it('asks the server to rename the thing, against the revision it is looking at', async () => {
    const { session, link } = await opened()
    link.handlers.rename_thing = () => ({ revision: 'main:4' })
    expect(await session.renameThing('s1', 'Takings')).toBe(true)
    expect(link.calls.find((c) => c.method === 'rename_thing')!.params).toEqual({ id: 's1', name: 'Takings', base: 'main:3' })
  })

  it('tells the person why a name was refused, and says it did not work', async () => {
    const { session, link } = await opened()
    link.handlers.rename_thing = () => {
      throw new ProtocolError('command_error', 'There is already a range called “Revenue”')
    }
    expect(await session.renameThing('s1', 'Revenue')).toBe(false)
    expect(session.state.notice).toMatchObject({ kind: 'error', text: 'There is already a range called “Revenue”' })
  })

  it('shows the new name on the sheet tab once the server says the sheets changed', async () => {
    const { session, link } = await opened()
    link.handlers.sheets = () => [{ id: 's1', name: 'Takings', rows: 2, cols: 2 }]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    expect(session.state.sheets.map((x) => x.name)).toEqual(['Takings'])
  })
})

describe('the name a new sheet is offered (UX-76, D550)', () => {
  it('is the next free "Sheet<n>", past the name of every sheet, slide, object and named range', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.tabs = () => [
      { kind: 'sheet', id: 's1', name: 'Sheet1' },
      { kind: 'slide', id: 'p1', name: 'Sheet3' },
    ]
    link.handlers.objects = (p: any) => ({ revision: 'main:3', sheet: p.sheet, objects: [image('o1', { name: 'Sheet2' })] })
    link.handlers.slide = () => ({ revision: 'main:3', objects: [] })
    link.handlers.names = () => ({ revision: 'main:3', names: [{ id: 'r1', name: 'Sheet4', scope: null, kind: 'range', sheet: 's1', region: null }] })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.freeSheetName()).toBe('Sheet5')
  })
})

describe('names, tables and queries (E6.5)', () => {
  const SALES = {
    id: 'r1sales',
    name: 'Sales',
    scope: null,
    kind: 'range',
    header: true,
    grows: true,
    purpose: 'input',
    column_purposes: [],
    sheet: 's1',
    sheet_name: 'Budget',
    region: { sheet: 's1', row0: 0, col0: 0, row1: 3, col1: 2 },
    a1: 'Budget!A1:C4',
    anchor: null,
    columns: [],
    rows: 3,
  }

  it('loads the names with the document and loads them again when they change', async () => {
    const { session, link } = await opened()
    expect(session.state.names).toEqual([])
    link.handlers.names = () => ({ revision: 'main:4', names: [SALES] })
    link.push('names', { type: 'names' })
    await session.settled()
    expect(session.state.names.map((n) => n.name)).toEqual(['Sales'])
  })

  it('defines, renames and removes a name with the revision it saw', async () => {
    const { session, link } = await opened()
    link.handlers.define_name = () => ({ revision: 'main:4' })
    link.handlers.rename_name = () => ({ revision: 'main:5' })
    link.handlers.remove_name = () => ({ revision: 'main:6' })
    const draft = { name: 'Sales', scope: null, range: SALES.region, header: true, grows: true, purpose: 'input' as const }
    expect(await session.defineName(draft)).toBe(true)
    expect(link.last('define_name')).toEqual({ definition: draft, base: 'main:3' })
    expect(await session.renameName('Sales', 'Revenue', null)).toBe(true)
    expect(link.last('rename_name')).toMatchObject({ old: 'Sales', new: 'Revenue', scope: null })
    expect(await session.removeName('Revenue', null)).toBe(true)
    expect(link.last('remove_name')).toMatchObject({ name: 'Revenue', scope: null })
  })

  it('names and describes cells that have no name yet, in one request (D1317)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.name_and_describe_range = () => ({ revision: 'main:4', id: 'r9', name: 'Costs' })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    const region = { sheet: 's1', row0: 1, col0: 1, row1: 2, col1: 2 }
    expect(await session.nameAndDescribeRange(region, 'Costs', 'What we spend')).toBe('r9')
    expect(link.last('name_and_describe_range')).toEqual({ range: region, name: 'Costs', description: 'What we spend', base: 'main:3' })
    link.handlers.name_and_describe_range = () => {
      throw new ProtocolError('command_error', 'somebody else has that name')
    }
    expect(await session.nameAndDescribeRange(region, 'Costs', '')).toEqual({ refused: 'somebody else has that name' })
    expect(session.state.notice).toBeNull() // the dialog says it, where she typed the name
  })
  it('says why a name was refused and answers false', async () => {
    const { session, link } = await opened()
    link.handlers.define_name = () => {
      throw new ProtocolError('bad_request', 'define_name: B3 is a cell, not a name')
    }
    expect(await session.defineName({ name: 'B3', scope: null, header: false, grows: false, purpose: 'data' })).toBe(false)
    expect(session.state.notice?.text).toMatch(/cell, not a name/)
  })

  it('previews a query and puts one into a cell', async () => {
    const { session, link } = await opened()
    link.handlers.sql_preview = () => ({ ok: true, columns: ['Region'], rows: [['North']], row_count: 1, ms: 0.4 })
    link.handlers.define_sql = () => ({ revision: 'main:4' })
    expect(await session.sqlPreview('SELECT Region FROM Sales', 's1')).toMatchObject({ ok: true, row_count: 1 })
    expect(link.last('sql_preview')).toEqual({ query: 'SELECT Region FROM Sales', sheet: 's1', limit: 20 })
    expect(await session.defineSql('s1', 5, 0, 'SELECT 1', 'ByRegion')).toBe(true)
    expect(link.last('define_sql')).toEqual({ sheet: 's1', row: 5, col: 0, query: 'SELECT 1', name: 'ByRegion', base: 'main:3' })
  })

  it('asks again for the figure of a chart that reads a name when any cell changes', async () => {
    const { session, link } = await opened()
    link.handlers.chart_figure = () => ({ revision: 'main:3', figure: { data: [], layout: {} } })
    link.push('chart', { id: 'c1', definition: { format: 3, id: 'c1', title: '', legend: true, subplots: [{ source: { named: 'r1', series_in: 'columns', header_row: true }, kind: 'bar', channels: {}, options: { gridlines: true }, axis_titles: { x: '', y: '' } }] } })
    await session.ensureFigure('c1')
    expect(session.figureOf('c1')).not.toBeNull()
    link.push('cells', { sheet: 's2', positions: [[40, 40]], cells: [] })
    expect(session.figureOf('c1')).toBeNull()
  })
})

describe('pivot tables (E6.30)', () => {
  const DEFINITION = {
    format: 1 as const,
    source: 'Sales',
    rows: ['Region'],
    columns: [],
    values: [{ field: 'Amount', aggregation: 'sum' as const, name: '' }],
    filters: [],
    total_row: true,
    total_column: true,
  }
  const LABELS = { total: 'Total', blank: '(blank)', row_header: 'Rows', sum_of: 'Sum of {field}', count_of: 'c', average_of: 'a', min_of: 'm', max_of: 'M' }
  const PIVOT = {
    name: 'SalesPivot',
    definition: DEFINITION,
    labels: LABELS,
    anchor: { sheet: 's1', row: 0, col: 0 },
    region: { sheet: 's1', row0: 0, col0: 0, row1: 4, col1: 1 },
    a1: 'Budget!A1:B5',
    placed: true,
    error: null,
    header_rows: 1,
    header_roles: [['corner', 'header']],
    total_row: true,
    total_column: false,
  }

  it('loads the pivots with the document, and again when they change', async () => {
    const { session, link } = await opened()
    expect(session.state.pivots).toEqual([])
    link.handlers.pivots = () => ({ revision: 'main:4', pivots: [PIVOT] })
    link.push('pivots', { type: 'pivots' })
    await session.settled()
    expect(session.state.pivots.map((p) => p.name)).toEqual(['SalesPivot'])
  })

  it('opens a document whose server does not know pivot tables', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    delete link.handlers.pivots
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.state.pivots).toEqual([])
  })

  it('asks again when cells or rows change while there are pivots, and not while there are none', async () => {
    const { session, link } = await opened()
    let asked = 0
    link.handlers.pivots = () => {
      asked++
      return { revision: 'main:4', pivots: [PIVOT] }
    }
    link.push('cells', { sheet: 's1', positions: [[1, 1]], cells: [] })
    await session.settled()
    expect(asked).toBe(0) // no pivot yet: nothing to keep up
    link.push('pivots', { type: 'pivots' })
    await session.settled()
    expect(asked).toBe(1)
    link.push('cells', { sheet: 's1', positions: [[1, 1]], cells: [] })
    link.push('cells', { sheet: 's1', positions: [[2, 1]], cells: [] })
    link.push('structure', { sheet: 's1' })
    await session.settled()
    expect(asked).toBeGreaterThanOrEqual(2)
    expect(asked).toBeLessThan(5) // asks that came while one was out are one more, not each their own
  })

  it('makes a pivot on a sheet of its own or at a cell, with the revision it saw', async () => {
    const { session, link } = await opened()
    link.handlers.define_pivot = () => ({ revision: 'main:4', sheet: 's9' })
    expect(await session.definePivot('SalesPivot', DEFINITION, LABELS, { newSheet: 'Pivot' })).toBe('s9')
    expect(link.last('define_pivot')).toEqual({ name: 'SalesPivot', definition: DEFINITION, labels: LABELS, new_sheet: 'Pivot', base: 'main:3' })
    await session.definePivot('SalesPivot', DEFINITION, LABELS, { sheet: 's1', row: 10, col: 7 })
    expect(link.last('define_pivot')).toEqual({ name: 'SalesPivot', definition: DEFINITION, labels: LABELS, sheet: 's1', row: 10, col: 7, base: 'main:3' })
  })

  it('changes, deletes and turns a pivot into SQL', async () => {
    const { session, link } = await opened()
    link.handlers.update_pivot = () => ({ revision: 'main:4' })
    link.handlers.delete_pivot = () => ({ revision: 'main:5' })
    link.handlers.pivot_to_sql = () => ({ revision: 'main:6' })
    link.handlers.pivot_sql = () => ({ sql: 'SELECT 1' })
    expect(await session.updatePivot('SalesPivot', DEFINITION)).toBe(true)
    expect(link.last('update_pivot')).toEqual({ name: 'SalesPivot', definition: DEFINITION, base: 'main:3' })
    await session.updatePivot('SalesPivot', DEFINITION, LABELS)
    expect(link.last('update_pivot')).toMatchObject({ labels: LABELS })
    expect(await session.pivotSql('SalesPivot')).toBe('SELECT 1')
    expect(link.last('pivot_sql')).toEqual({ name: 'SalesPivot' })
    expect(await session.pivotToSql('SalesPivot')).toBe(true)
    expect(link.last('pivot_to_sql')).toEqual({ name: 'SalesPivot', base: 'main:3' })
    expect(await session.deletePivot('SalesPivot')).toBe(true)
    expect(link.last('delete_pivot')).toEqual({ name: 'SalesPivot', base: 'main:3' })
  })

  it('says why a pivot was refused and answers null or false', async () => {
    const { session, link } = await opened()
    link.handlers.define_pivot = () => {
      throw new ProtocolError('command_error', 'SalesPivot is a name already')
    }
    link.handlers.pivot_sql = () => {
      throw new ProtocolError('command_error', 'the pivot gave nothing')
    }
    expect(await session.definePivot('SalesPivot', DEFINITION, LABELS, { newSheet: 'Pivot' })).toBeNull()
    expect(session.state.notice?.text).toMatch(/name already/)
    expect(await session.pivotSql('SalesPivot')).toBeNull()
  })

  it('lists the members of a field for a filter, quoting what it reads, and knows when there are more', async () => {
    const { session, link } = await opened()
    link.handlers.sql_preview = () => ({ ok: true, columns: ['Unit "price"'], rows: [['a'], [null], ['c']], row_count: 3, ms: 0.1 })
    expect(await session.pivotMembers('Sales', 'Unit "price"', 's1', 2)).toEqual({ members: ['a', null], more: true })
    expect(link.last('sql_preview')).toEqual({
      query: 'SELECT DISTINCT "Unit ""price""" FROM "Sales" ORDER BY "Unit ""price""" LIMIT 3',
      sheet: 's1',
      limit: 3,
    })
    link.handlers.sql_preview = () => ({ ok: false, error: { code: '#SQL!', detail: 'no such column' } })
    expect(await session.pivotMembers('Sales', 'x', 's1')).toBeNull()
  })
})

describe('searching', () => {
  const QUERY = { mode: 'text', text: '€', match_case: false, whole: 'none' } as const
  const ANSWER = { revision: 'main:3', matches: [], left_out: [], counts: { text: 0, formulas: 0, values: 0 }, total: 0, truncated: false, timed_out: false }

  it('looks in all three kinds on the scope it is given, and answers what the server says', async () => {
    const { session, link } = await opened()
    link.handlers.search_find = () => ANSWER
    expect(await session.searchFind(QUERY, ['text', 'formulas', 'values'], { sheet: 's1' })).toEqual(ANSWER)
    expect(link.last('search_find')).toEqual({ query: QUERY, kinds: ['text', 'formulas', 'values'], scope: { sheet: 's1' } })
  })

  it('does not make a noise when a search cannot be answered while she types', async () => {
    const { session, link } = await opened()
    link.handlers.search_find = () => {
      throw new ProtocolError('internal', 'down')
    }
    expect(await session.searchFind(QUERY, ['text'], {})).toBeNull()
    expect(session.state.notice).toBeNull()
  })

  it('asks what a replacement would change, without a base: it changes nothing', async () => {
    const { session, link } = await opened()
    link.handlers.search_preview = () => ({ revision: 'main:3', changes: [], skipped: [], total: 0 })
    await session.searchPreview({ ...QUERY, replace: [{ text: 'EUR ' }] }, ['text'], {}, [{ at: { sheet: 's1', row: 0, col: 0 }, match: null }])
    expect(link.last('search_preview')).toEqual({
      query: { ...QUERY, replace: [{ text: 'EUR ' }] },
      kinds: ['text'],
      scope: {},
      leave: [{ at: { sheet: 's1', row: 0, col: 0 }, match: null }],
    })
  })

  it('replaces against the revision it is looking at, and tells the person what the server refused', async () => {
    const { session, link } = await opened()
    link.handlers.search_replace = () => ({ revision: 'main:4', replaced: 2, skipped: [] })
    expect(await session.searchReplace({ ...QUERY, replace: [{ text: 'EUR ' }] }, ['text'], { sheet: 's1' }, [])).toEqual({ revision: 'main:4', replaced: 2, skipped: [] })
    expect(link.last('search_replace')).toMatchObject({ kinds: ['text'], scope: { sheet: 's1' }, leave: [], base: 'main:3' })
    link.handlers.search_replace = () => {
      throw new ProtocolError('bad_request', 'search_replace: that would change 20000 cells, at most 10000 at a time: narrow the search')
    }
    expect(await session.searchReplace(QUERY, ['text'], {}, [])).toBe(false)
    expect(session.state.notice?.text).toMatch(/narrow the search/)
  })
})

describe('random numbers, alternatives and following a computation (E6.21–E6.23)', () => {
  const TRACE = {
    revision: 'main:3',
    trace: {
      sheet: 's1',
      row: 7,
      col: 1,
      reach: 'group',
      cells: [[1, 1, 'input'], [7, 1, 'calc']],
      other: {},
      total: 2,
      connected: true,
      truncated: false,
    },
  }

  it('starts with the random state the server has', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.random_state = () => ({ revision: 'main:3', seed: 7, draw: 3 })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.state.random).toEqual({ seed: 7, draw: 3 })
  })

  it('opens a server that does not know random numbers yet', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    delete link.handlers.random_state
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.state.random).toEqual({ seed: 0, draw: 0 })
  })

  it('follows a resample or a new seed that anybody made', async () => {
    const { session, link } = await opened()
    link.push('random', { type: 'random', seed: 5, draw: 2 })
    expect(session.state.random).toEqual({ seed: 5, draw: 2 })
  })

  it('resamples by one draw, or by as many as asked', async () => {
    const { session, link } = await opened()
    link.handlers.resample = () => ({ revision: 'main:4', draw: 1 })
    expect(await session.resample()).toBe(true)
    expect(link.last('resample')).toEqual({ steps: 1, base: 'main:3' })
    await session.resample(4)
    expect(link.last('resample').steps).toBe(4)
  })

  it('tells why a resample did not work', async () => {
    const { session, link } = await opened()
    link.handlers.resample = () => {
      throw new ProtocolError('forbidden', 'viewers cannot resample')
    }
    expect(await session.resample()).toBe(false)
    expect(session.state.notice?.text).toContain('only look')
  })

  it('sets a seed', async () => {
    const { session, link } = await opened()
    link.handlers.set_random_seed = () => ({ revision: 'main:4' })
    expect(await session.setRandomSeed(42)).toBe(true)
    expect(link.last('set_random_seed')).toEqual({ seed: 42, base: 'main:3' })
  })

  it('previews a distribution, and gives the reason when it cannot', async () => {
    const { session, link } = await opened()
    link.handlers.random_preview = () => ({ formula: '=RANDOM("normal",1,2)', excel: '=NORMINV(RAND(),1,2)', continuous: true, draws: [1, 2, 3] })
    const ok = await session.randomPreview({ distribution: 'normal', params: [1, 2] })
    expect(ok).toEqual({ formula: '=RANDOM("normal",1,2)', excel: '=NORMINV(RAND(),1,2)', continuous: true, draws: [1, 2, 3] })
    link.handlers.random_preview = () => {
      throw new ProtocolError('command_error', 'normal needs a spread above 0')
    }
    expect(await session.randomPreview({ distribution: 'normal', params: [1, -2] })).toEqual({ error: 'normal needs a spread above 0' })
    expect(session.state.notice).toBeNull() // a typo in the dialog is the dialog's to say, not a notice
  })

  it('asks for the table of outcomes of a cell', async () => {
    const { session, link } = await opened()
    link.handlers.outcome_table = () => ({ revision: 'main:3', table: { inputs: [], rows: [], sampled: false, sensitivity: [] } })
    expect(await session.outcomeTable('s1', 8, 1)).toEqual({ inputs: [], rows: [], sampled: false, sensitivity: [] })
    expect(link.last('outcome_table')).toEqual({ sheet: 's1', row: 8, col: 1, combine: 'all' })
    await session.outcomeTable('s1', 8, 1, 'pair')
    expect(link.last('outcome_table').combine).toBe('pair')
  })

  it('has no table for a cell that depends on no alternatives, and false when the server refuses', async () => {
    const { session, link } = await opened()
    link.handlers.outcome_table = () => ({ revision: 'main:3', table: null })
    expect(await session.outcomeTable('s1', 4, 1)).toBeNull()
    link.handlers.outcome_table = () => {
      throw new ProtocolError('command_error', 'pairing needs as many alternatives each')
    }
    expect(await session.outcomeTable('s1', 8, 1, 'pair')).toBe(false)
  })

  it('follows a computation: asks for the window and keeps what lights up', async () => {
    const { session, link } = await opened()
    link.handlers.trace = () => TRACE
    await session.follow('s1', 7, 1, 'group', [0, 0, 50, 15])
    expect(link.last('trace')).toEqual({ sheet: 's1', row: 7, col: 1, reach: 'group', window: [0, 0, 50, 15] })
    expect(session.state.trace?.cells).toEqual([[1, 1, 'input'], [7, 1, 'calc']])
    expect(session.state.trace?.connected).toBe(true)
  })

  it('stops following', async () => {
    const { session, link } = await opened()
    link.handlers.trace = () => TRACE
    await session.follow('s1', 7, 1, 'group', [0, 0, 50, 15])
    session.unfollow()
    expect(session.state.trace).toBeNull()
  })

  it('asks again when cells change while a computation is followed', async () => {
    const { session, link } = await opened()
    link.handlers.trace = () => TRACE
    await session.follow('s1', 7, 1, 'chain', [0, 0, 50, 15])
    link.push('cells', { sheet: 's1', positions: [[1, 1]], cells: [[1, 1, { t: 'int', v: 5 }]] })
    link.push('cells', { sheet: 's1', positions: [[2, 1]], cells: [[2, 1, { t: 'int', v: 6 }]] })
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(link.count('trace')).toBe(2) // once for the call, once for both changes
    expect(link.last('trace').reach).toBe('chain')
  })

  it('does not ask again when nothing is followed', async () => {
    const { link } = await opened()
    link.push('cells', { sheet: 's1', positions: [[1, 1]], cells: [[1, 1, { t: 'int', v: 5 }]] })
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(link.count('trace')).toBe(0)
  })

  it('stops following a computation whose cell cannot be found any more', async () => {
    const { session, link } = await opened()
    link.handlers.trace = () => TRACE
    await session.follow('s1', 7, 1, 'group', [0, 0, 50, 15])
    link.handlers.trace = () => {
      throw new ProtocolError('command_error', 'there is no such sheet')
    }
    link.push('tabs', {})
    await vi.waitFor(() => expect(session.state.trace).toBeNull())
  })
})

describe('the language of the server’s own messages (D323)', () => {
  const openWith = async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    link.handlers.set_locale = (params) => ({ locale: params.locale })
    link.handlers.snapshot = () => ({ state: { sheets: [], order: [] }, revision: 'main:3', app: 'computes' })
    const session = new Session(() => link, {})
    return { link, session }
  }

  it('tells the server when the person picks another language, and stops when the session closes', async () => {
    const { useI18n } = await import('~/lib/i18n')
    await useI18n().choose('en')
    const { link, session } = await openWith()
    await session.open().catch(() => undefined) // what the other handlers lack is not what this is about
    await useI18n().choose('de')
    expect(link.calls.filter((c) => c.method === 'set_locale')).toEqual([{ method: 'set_locale', params: { locale: 'de' } }])
    session.close()
    await useI18n().choose('en')
    expect(link.calls.filter((c) => c.method === 'set_locale')).toHaveLength(1)
  })

  it('tells a renewed connection the language that was chosen since the first one began', async () => {
    const { useI18n } = await import('~/lib/i18n')
    await useI18n().choose('de')
    const { link, session } = await openWith()
    link.welcome = { ...WELCOME, locale: 'en' }
    await session.open().catch(() => undefined)
    expect(link.calls.filter((c) => c.method === 'set_locale')).toEqual([{ method: 'set_locale', params: { locale: 'de' } }])
    session.close()
    await useI18n().choose('en')
  })
})

describe('references to things in a workbook (E5.20, D551)', () => {
  it('offers the sheet in sight and the named things floating on the sheet', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.sheets = () => [
      { id: 's1', name: 'Budget', rows: 2, cols: 2 },
      { id: 's2', name: 'Plan', rows: 2, cols: 2 },
    ]
    link.handlers.objects = (p: any) => ({
      revision: 'main:3',
      sheet: p.sheet,
      objects: [
        { id: `${p.sheet}-pic`, name: `Logo ${p.sheet}`, kind: 'image', anchor: { kind: 'cell', holder: p.sheet, row: 0, col: 0, dx: 0, dy: 0 }, w: 10, h: 10 },
      ],
    })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect((await session.thingsToReference()).map((t) => t.name).sort()).toEqual(['Budget', 'Logo s1'])
    await session.goToThing('s2-pic')
    expect(session.state.activeSheet).toBe('s2')
    expect(session.state.pointed).toMatchObject({ id: 's2-pic', holder: 's2' })
    expect(session.state.wayBack).toEqual({ holder: 's1', anchor: null })
  })

  it('offers the named ranges on the sheet in sight, and goes to one on another sheet (D552)', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    link.handlers.sheets = () => [
      { id: 's1', name: 'Budget', rows: 2, cols: 2 },
      { id: 's2', name: 'Plan', rows: 2, cols: 2 },
    ]
    const range = (id: string, name: string, sheet: string, kind = 'range') => ({
      id,
      name,
      scope: null,
      kind,
      header: false,
      grows: false,
      purpose: 'data',
      column_purposes: [],
      sheet,
      sheet_name: sheet,
      region: { sheet, row0: 1, col0: 1, row1: 2, col1: 2 },
      a1: 'B2:C3',
      anchor: null,
      columns: [],
      rows: 2,
    })
    link.handlers.names = () => ({ revision: 'main:3', names: [range('r1', 'Revenue', 's1'), range('r2', 'Costs', 's2')] })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    const offered = await session.thingsToReference()
    expect(offered.filter((t) => t.kind === 'range')).toEqual([{ id: 'r1', name: 'Revenue', kind: 'range' }])
    await session.goToThing('r2')
    expect(session.state.activeSheet).toBe('s2')
    expect(session.state.pointed).toMatchObject({ id: 'r2', holder: 's2' })
    expect(session.state.wayBack).toEqual({ holder: 's1', anchor: null })
  })

  it('knows a range is gone once its name is, and keeps the name a reference was written with current', async () => {
    const link = new FakeServer('computes', { welcome: WELCOME })
    server(link)
    const named = { id: 'r1', name: 'Revenue', scope: null, kind: 'range', header: false, grows: false, purpose: 'data', column_purposes: [], sheet: 's1', sheet_name: 'Sheet1', region: null, a1: null, anchor: null, columns: [], rows: 0 }
    link.handlers.names = () => ({ revision: 'main:3', names: [named] })
    const session = new Session(() => link, { retryDelays: [0], storage: memoryStorage() })
    await session.open()
    expect(session.nameOf('r1')).toBe('Revenue')
    expect(session.isGone('r1')).toBe(false)
    link.handlers.names = () => ({ revision: 'main:4', names: [{ ...named, name: 'Takings' }] })
    link.push('names', { type: 'names' })
    await session.settled()
    expect(session.nameOf('r1')).toBe('Takings')
    link.handlers.names = () => ({ revision: 'main:5', names: [] })
    link.push('names', { type: 'names' })
    await session.settled()
    expect(session.isGone('r1')).toBe(true)
  })
})

describe('a range to blank in an imported workbook (D723)', () => {
  it('names the cells on the sheet on show, and nothing for what is not a range', async () => {
    const { session } = await opened()
    expect(session.redactionRangePart(' a1:$b$5 ')).toBe('s1!A1:B5')
    expect(session.redactionRangePart('C7')).toBe('s1!C7')
    expect(session.redactionRangePart('Payments')).toBeNull()
    expect(session.redactionRangePart('A0')).toBeNull()
  })
})

describe('slides among the sheets (E6.31, D1471, D1473)', () => {
  const box = (id: string, extra: object = {}) => ({
    id,
    kind: 'text',
    w: 400,
    h: 120,
    style: 'plain-box',
    paragraph: { id, style: 'body-text', text: 'East leads', runs: [] },
    ref: null,
    rotation: 0,
    snap: false,
    anchor: { kind: 'slide', holder: 'p1', x: 100, y: 80 },
    ...extra,
  })
  async function withASlide() {
    const opening = await opened()
    const { link, session } = opening
    link.handlers.tabs = () => [
      { kind: 'sheet', id: 's1', name: 'Budget' },
      { kind: 'slide', id: 'p1', name: 'Sales chart' },
    ]
    link.handlers.slide = (p: any) => ({ revision: 'main:3', slide: p.slide, objects: [box('t1')] })
    link.handlers.shapes = () => ({ library: [{ format: 1, id: 'circle', name: 'Circle', path: 'M0 0', aspect: 1 }], document: [] })
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    return opening
  }

  it('reads the sheets and slides as one list of tabs, and the objects of each slide', async () => {
    const { session } = await withASlide()
    expect(session.state.tabs).toEqual([
      { kind: 'sheet', id: 's1', name: 'Budget' },
      { kind: 'slide', id: 'p1', name: 'Sales chart' },
    ])
    expect(session.slideObjects('p1').map((o) => o.id)).toEqual(['t1'])
    expect(session.sheetObjects('s1')).toEqual([])
    expect(session.state.library.map((s) => s.id)).toEqual(['circle'])
  })

  it('reads the tabs again when the server says they changed', async () => {
    const { session, link } = await withASlide()
    link.handlers.tabs = () => [{ kind: 'sheet', id: 's1', name: 'Budget' }]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    expect(session.state.tabs.map((tab) => tab.id)).toEqual(['s1'])
  })

  it('shows a slide with nothing selected, and a sheet again when the slide is gone', async () => {
    const { session, link } = await withASlide()
    await session.showSlide('p1')
    expect(session.state.activeSlide).toBe('p1')
    await session.select('t1')
    expect(link.last('lock')).toEqual({ regions: [{ kind: 'objects', holder: 'p1', ids: ['t1'] }] })
    link.handlers.tabs = () => [{ kind: 'sheet', id: 's1', name: 'Budget' }]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    expect(session.state.activeSlide).toBe('')
    expect(session.state.selected).toBe(null)
  })

  it('shows the tab before a slide that went, or the one after it when it was the first', async () => {
    const { session, link } = await withASlide()
    link.handlers.tabs = () => [
      { kind: 'sheet', id: 's1', name: 'Budget' },
      { kind: 'slide', id: 'p1', name: 'Sales chart' },
      { kind: 'sheet', id: 's2', name: 'Costs' },
    ]
    link.handlers.sheets = () => [{ id: 's1', name: 'Budget', rows: 2, cols: 2 }, { id: 's2', name: 'Costs', rows: 0, cols: 0 }]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    session.state.activeSheet = 's2' // the person came to the slide from Costs
    await session.showSlide('p1')
    link.handlers.tabs = () => [
      { kind: 'sheet', id: 's1', name: 'Budget' },
      { kind: 'sheet', id: 's2', name: 'Costs' },
    ]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    expect([session.state.activeSlide, session.state.activeSheet]).toEqual(['', 's1'])

    link.handlers.tabs = () => [
      { kind: 'slide', id: 'p2', name: 'First' },
      { kind: 'sheet', id: 's1', name: 'Budget' },
    ]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    await session.showSlide('p2')
    link.handlers.tabs = () => [{ kind: 'sheet', id: 's1', name: 'Budget' }]
    link.push('tabs', { type: 'tabs' })
    await session.settled()
    expect([session.state.activeSlide, session.state.activeSheet]).toEqual(['', 's1'])
  })

  it('moves, resizes and adds on a slide with the words creates uses', async () => {
    const { session, link } = await withASlide()
    await session.showSlide('p1')
    for (const method of ['move_object', 'resize_object', 'add_object', 'add_image']) link.handlers[method] = () => ({ revision: 'main:4', object: 'o9' })
    await session.move('t1', 300, 200)
    expect(link.last('move_object')).toMatchObject({ id: 't1', x: 300, y: 200 })
    await session.resize('t1', { x: 280, y: 180, w: 500, h: 160 })
    expect(link.last('resize_object')).toMatchObject({ id: 't1', x: 280, y: 180, w: 500, h: 160 })
    await session.addText({ x: 10, y: 20, w: 400, h: 120 })
    expect(link.last('add_object')).toMatchObject({ slide: 'p1', kind: 'text', x: 10, y: 20, w: 400, h: 120 })
    await session.addImage({ data: 'AA==', alt: '', sourceName: 'a.gif', sourcePath: null }, { x: 0, y: 0, w: 40, h: 20 })
    expect(link.last('add_image')).toMatchObject({ slide: 'p1', x: 0, y: 0, w: 40, h: 20 })
    await session.addImage({ data: 'AA==', alt: '', sourceName: 'a.gif', sourcePath: null }, { row: 1, col: 2, w: 40, h: 20 })
    expect(link.last('add_image')).toMatchObject({ sheet: 's1', row: 1, col: 2 })
  })

  it('puts a new container on the slide on show, not on the sheet behind it', async () => {
    const { session, link } = await withASlide()
    session.state.containerTypes = [{ type: 'latex', title: 'LaTeX', example: 'x^2' }]
    link.handlers.add_container = () => ({ revision: 'main:4', object: 'o9', container: 'r9' })
    await session.addContainer('latex', { row: 3, col: 2, w: 420, h: 240 })
    expect(link.last('add_container')).toMatchObject({ sheet: 's1', row: 3, col: 2 })
    await session.showSlide('p1')
    expect(await session.addContainer('latex', { row: 3, col: 2, w: 420, h: 240 })).toBe('o9')
    const sent = link.last('add_container')
    expect(sent).toMatchObject({ slide: 'p1', type: 'latex', fit: true })
    expect(sent).not.toHaveProperty('sheet')
    expect(session.state.selected).toBe('o9')
  })

  it('keeps working with a server from before slides: the tabs are its sheets', async () => {
    const { session } = await opened()
    expect(session.state.tabs).toEqual([{ kind: 'sheet', id: 's1', name: 'Budget' }])
  })
})

describe('a chart becomes a slide (E6.31, D1475)', () => {
  const DRAFT = {
    title: '',
    legend: true,
    subplots: [{ source: { range: chartRange('s1', 0, 0, 3, 1), series_in: 'columns' as const, header_row: true }, kind: 'bar', channels: {}, options: { gridlines: true }, axis_titles: { x: null, y: null } }],
  }

  it('makes a chart as a new slide after the tab shown, on the slide shown or on the sheet shown, in one call', async () => {
    const { session, link } = await opened()
    link.handlers.insert_chart = (p: any) => ({ revision: 'main:4', object: 'o9', slide: p.show_as === 'sheet' ? null : 'p1', chart: 'g1' })
    expect(await session.insertChart(DRAFT, 'slide', 'Sales')).toEqual({ object: 'o9', slide: 'p1' })
    expect(link.last('insert_chart')).toMatchObject({ definition: DRAFT, show_as: 'slide', place: { after: 's1' }, name: 'Sales' })
    session.state.activeSlide = 'p1'
    await session.insertChart(DRAFT, 'slide', '')
    expect(link.last('insert_chart')).toMatchObject({ place: { after: 'p1' } })
    await session.insertChart(DRAFT, 'on_slide', 'Sales 2')
    expect(link.last('insert_chart')).toMatchObject({ show_as: 'on_slide', place: { slide: 'p1' } })
    session.state.activeSlide = ''
    expect(await session.insertChart(DRAFT, 'sheet', 'Sales 3', { row: 5, col: 1, w: 480, h: 300 })).toEqual({ object: 'o9', slide: null })
    expect(link.last('insert_chart')).toMatchObject({ show_as: 'sheet', place: { sheet: 's1', row: 5, col: 1, w: 480, h: 300 } })
  })

  it('previews a draft, or says why it cannot be a chart (D1863)', async () => {
    const { session, link } = await opened()
    const figure = { data: [], layout: {} }
    const READING = { columns: [], channels: {}, left_out: [], axis_titles: {}, options: {}, problems: [] }
    link.handlers.preview_figure = () => ({ revision: 'main:3', figure, reading: READING })
    expect(await session.previewFigure(DRAFT)).toEqual({ figure, reading: READING })
    expect(link.last('preview_figure')).toEqual({ draft: DRAFT })
    link.handlers.preview_figure = () => {
      throw new ProtocolError('command_error', "a chart's range must be inside the sheet")
    }
    expect(await session.previewFigure(DRAFT)).toEqual({ problem: "a chart's range must be inside the sheet" })
  })

  it('changes a chart, says what it knows of it, and says when somebody else has changed it (D1876)', async () => {
    const { session, link } = await opened()
    link.handlers.update_chart = () => ({ revision: 'main:4' })
    const mine = { ...DRAFT, title: 'Mine' }
    expect(await session.updateChart('g1', mine, DRAFT, 'Regions')).toBe(true)
    expect(link.last('update_chart')).toEqual({ id: 'g1', definition: mine, was: DRAFT, name: 'Regions', base: 'main:3' })
    await session.updateChart('g1', mine, DRAFT)
    expect(link.last('update_chart')).not.toHaveProperty('name')
    link.handlers.update_chart = () => {
      throw new ProtocolError('conflict', 'This chart has been changed by someone else')
    }
    expect(await session.updateChart('g1', mine, DRAFT)).toBe('changed')
    expect(session.state.notice).toBeNull() // (the panel says it, and what can be done)
    link.handlers.update_chart = () => {
      throw new ProtocolError('command_error', 'There is already a chart called “Regions”')
    }
    expect(await session.updateChart('g1', mine, DRAFT)).toBe(false)
    expect(session.state.notice?.text).toMatch(/already/)
  })

  it('tells who listens of inserted rows before anything else is read again', async () => {
    const { session, link } = await opened()
    const heard: unknown[] = []
    const listen = (edit: unknown) => heard.push(edit)
    session.onStructure.add(listen)
    link.push('structure', { sheet: 's1', axis: 'row', insert: true, at: 2, count: 1 })
    expect(heard).toMatchObject([{ sheet: 's1', axis: 'row', insert: true, at: 2, count: 1 }])
    session.onStructure.delete(listen)
    link.push('structure', { sheet: 's1', axis: 'row', insert: true, at: 2, count: 1 })
    expect(heard).toHaveLength(1)
  })

  it('draws charts again when the look of cells or of a style changes: they show dates as cells do (D1872)', async () => {
    const { session, link } = await opened()
    link.handlers.chart_figure = () => ({ revision: 'main:3', figure: { data: [], layout: {} } })
    for (const [event, data] of [['cell_styles', { sheet: 's1', area: [0, 0, 1, 1] }], ['styles', { type: 'styles', styles: [] }]] as const) {
      await session.ensureFigure('c1')
      const before = session.state.contentChanges
      link.push(event, data)
      await vi.waitFor(() => expect(session.figureOf('c1')).toBeNull())
      expect(session.state.contentChanges).toBeGreaterThan(before) // (a preview asks again too)
    }
  })

  it('asks for the catalogue of chart kinds once, and again after it could not be had', async () => {
    const { session, link } = await opened()
    link.handlers.chart_kinds = () => {
      throw new ProtocolError('unknown_method', 'chart_kinds')
    }
    expect(await session.chartKinds()).toEqual([])
    link.handlers.chart_kinds = () => [{ id: 'bar' }]
    expect(await session.chartKinds()).toEqual([{ id: 'bar' }])
    link.handlers.chart_kinds = () => []
    expect(await session.chartKinds()).toEqual([{ id: 'bar' }])
  })

  it('counts every change of cells, for a preview to ask again', async () => {
    const { session, link } = await opened()
    const before = session.state.contentChanges
    link.push('cells', { sheet: 's2', positions: [[40, 40]], cells: [] })
    expect(session.state.contentChanges).toBe(before + 1)
  })

  it('says why a chart was not made, and makes nothing', async () => {
    const { session, link } = await opened()
    link.handlers.insert_chart = () => {
      throw new ProtocolError('command_error', 'There is already a sheet called "Sales".')
    }
    expect(await session.insertChart(DRAFT, 'slide', 'Sales')).toBeNull()
    expect(session.state.notice?.text).toContain('already a sheet called')
  })

  it('moves a chart of a sheet to a new slide and gives its id', async () => {
    const { session, link } = await opened()
    link.handlers.move_to_slide = () => ({ revision: 'main:4', slide: 'p1' })
    expect(await session.moveToSlide('o9')).toBe('p1')
    expect(link.last('move_to_slide')).toMatchObject({ object: 'o9' })
  })

  it('moves a chart of a slide to a sheet and gives the sheet', async () => {
    const { session, link } = await opened()
    link.handlers.move_to_sheet = () => ({ revision: 'main:4', sheet: 's1' })
    expect(await session.moveToSheet('o9')).toBe('s1')
    expect(link.last('move_to_sheet')).toMatchObject({ object: 'o9' })
  })

  it('says why a chart was not moved to a sheet', async () => {
    const { session, link } = await opened()
    link.handlers.move_to_sheet = () => {
      throw new ProtocolError('locked', 'ben is working there right now. Try again when they are done.')
    }
    expect(await session.moveToSheet('o9')).toBeNull()
    expect(session.state.notice?.text).toContain('ben is working there')
  })

  it('asks the server for the next free name, and has none from an older one', async () => {
    const { session, link } = await opened()
    link.handlers.free_name = (p: any) => ({ name: p.kind === 'chart' ? 'Chart 2' : '?' })
    expect(await session.freeName('chart')).toBe('Chart 2')
    link.handlers.free_name = () => {
      throw new ProtocolError('unknown_method', 'free_name')
    }
    expect(await session.freeName('chart')).toBeNull()
  })
})
