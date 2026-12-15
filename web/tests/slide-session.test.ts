import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { STYLE_MODEL } from './style-model.fixture'
import { ProtocolError, type Welcome } from '~/lib/protocol'
import { SlideSession } from '~/lib/slide-session'
import { POINT_MS } from '~/lib/base-session'
import { FakeServer } from './support/fake-server'

const WELCOME: Welcome = {
  user: 'ann',
  role: 'owner',
  doc: 'talk',
  app: 'creates',
  branch: 'main',
  revision: 'main:0',
  id: 1,
  color: '#e6194b',
  people: [],
  presence: [],
  checkpoints: [],
  limits: { max_text: 32767 },
  branches: [{ name: 'main', head: 'main:0', active: true, forked_from: null }],
  proposal: null,
  returned: null,
}

const RECT = { format: 1, id: 'rectangle', name: 'Rectangle', path: 'M0 0 L100 0 L100 100 L0 100 Z', aspect: null, text_area: { x: 0, y: 0, w: 100, h: 100 } }
const CIRCLE = { format: 1, id: 'circle', name: 'Circle', path: 'M50 0 A50 50 0 1 1 50 100 A50 50 0 1 1 50 0 Z', aspect: 1, text_area: { x: 15, y: 15, w: 70, h: 70 } }
// A style names the palette's roles in `css`/`computed` and carries the colours in `resolved`, which is what the
// page is drawn from (D200).
const BODY = { id: 'body-text', name: 'Body text', purpose: 'Running text', based_on: null, to_name: false, kind: 'paragraph', css: { color: '@text' }, computed: { color: '@text' }, resolved: { color: '#1f1a33' } }
const SHAPE_STYLE = { id: 'plain-shape', name: 'Plain shape', purpose: 'A shape', based_on: null, to_name: false, kind: 'outline', css: { fill: '@accent/14' }, computed: { color: '@text', fill: '@accent/14' }, resolved: { color: '#1f1a33', fill: 'rgba(91, 75, 196, 0.14)' } }
const PALETTE = {
  type: 'palette',
  roles: [
    { id: 'text', name: 'Text', purpose: 'the words you read', colour: '#1F1A33' },
    { id: 'accent', name: 'Accent', purpose: 'the one thing to notice', colour: '#5B4BC4' },
  ],
  readings: [{ foreground: 'text', background: 'page', ratio: 15.14, floor: 4.5, ok: true, words: true }],
}

// An object as the server sends it (E10.16, D177): the shared body's fields flat, the anchor nested — the same
// shape in all three apps, only `anchor` differing.
const paragraph = (id: string, words = '') => ({
  id,
  style: 'body-text',
  text: words,
  runs: words ? [[words.length, 'ana', null]] : [],
})

const text = (id: string, extra: object = {}) => ({
  id,
  kind: 'text',
  w: 400,
  h: 120,
  style: 'body-text',
  paragraph: paragraph(id),
  ref: null,
  imported: null,
  rotation: 0,
  snap: true,
  anchor: { kind: 'slide', holder: 's1', x: 100, y: 100 },
  ...extra,
})
const ASSET = { id: 'a'.repeat(64), format: 'gif', width: 20, height: 10, animated: false, data: 'AA==', first_frame: null }
const IMPORT = { asset: ASSET.id, alt: 'a chart', imported_by: 'ann', imported_at: '2026-11-07T10:00:00.000Z', source: 'disk', source_name: 'chart.gif', source_path: '/Users/ann/chart.gif' }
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
  anchor: { kind: 'slide', holder: 's1', x: 0, y: 0 },
  ...extra,
})

function server(link: FakeServer, objects: any[] = []) {
  link.handlers = {
    slides: () => [{ id: 's1', objects: objects.length }],
    slide: ({ slide }) => ({ revision: 'main:0', slide, objects: slide === 's1' ? objects : [] }),
    shapes: () => ({ library: [CIRCLE, RECT], document: [] }),
    images: () => [],
    styles: () => [BODY, SHAPE_STYLE],
    style_model: () => STYLE_MODEL,
    palette: () => PALETTE,
    log: () => [],
    chat_log: () => [],
    checkpoints: () => [],
    history: () => ({ can_undo: false, can_redo: false, undo_label: '', redo_label: '' }),
    branches: () => [{ name: 'main', head: 'main:0', active: true, forked_from: null }],
    restore_policy: () => ({ policy: 'consensus' }),
    ping: () => ({ revision: 'main:3', branch: 'main' }),
    add_object: () => ({ object: 'o1', revision: 'main:1' }),
    add_image: () => ({ object: 'o1', revision: 'main:1' }),
    move_object: () => ({ revision: 'main:2' }),
    resize_object: () => ({ revision: 'main:2' }),
    write_words: () => ({ revision: 'main:2' }),
    set_snap: () => ({ revision: 'main:2' }),
    describe_object: () => ({ revision: 'main:2' }),
    rotate_object: () => ({ revision: 'main:2' }),
    restack_object: () => ({ revision: 'main:2' }),
    restack_objects: () => ({ revision: 'main:2' }),
    remove_object: () => ({ revision: 'main:2' }),
    remove_objects: () => ({ revision: 'main:2' }),
    move_objects: () => ({ revision: 'main:2' }),
    align_objects: () => ({ revision: 'main:2' }),
    distribute_objects: () => ({ revision: 'main:2' }),
    size_objects: () => ({ revision: 'main:2' }),
    stack_objects: () => ({ revision: 'main:2' }),
    dock_objects: () => ({ revision: 'main:2' }),
    swap_objects: () => ({ revision: 'main:2' }),
    fill_objects: () => ({ revision: 'main:2' }),
    stretch_objects: () => ({ revision: 'main:2' }),
    group_objects: () => ({ group: 'g1', revision: 'main:2' }),
    ungroup_object: () => ({ revision: 'main:3' }),
    drop_object: (p: any) => (p.on === 'g1' ? { group: null, joined: 'g1', revision: 'main:2' } : { group: 'g2', joined: null, revision: 'main:2' }),
    take_out_object: (p: any) => ({ gone: p.id === 'last' ? 'g1' : null, revision: 'main:2' }),
    reorder_objects: () => ({ revision: 'main:2' }),
    add_slide: () => ({ slide: 's2', revision: 'main:2' }),
    lock: () => ({}),
    unlock: () => ({}),
    presence: () => ({}),
  }
}

async function opened(objects: any[] = []) {
  const link = new FakeServer('creates', { welcome: WELCOME })
  server(link, objects)
  const session = new SlideSession(() => link, { retryDelays: [1] })
  await session.open()
  return { link, session, state: session.state }
}

describe('opening a presentation', () => {
  it('loads the slides with their objects, the shapes on offer and the styles', async () => {
    const { state, session } = await opened([text('t1', { paragraph: paragraph('t1', 'Hello') })])
    expect(state.status).toBe('open')
    expect(state.slides).toEqual([{ id: 's1', objects: 1 }])
    expect(state.activeSlide).toBe('s1')
    expect(session.slideObjects('s1').map((o) => o.id)).toEqual(['t1'])
    expect(state.library.map((s) => s.id)).toEqual(['circle', 'rectangle'])
    expect(state.styles['body-text']!.css.color).toBe('@text')
    expect(state.styles['body-text']!.resolved.color).toBe('#1f1a33')
    expect(state.palette!.roles.map((r) => r.id)).toEqual(['text', 'accent'])
    expect(state.selected).toBeNull()
  })
  it('knows the outlines of the document by id', async () => {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link)
    link.handlers.shapes = () => ({ library: [CIRCLE], document: [RECT] })
    const session = new SlideSession(() => link)
    await session.open()
    expect(session.state.shapes.rectangle!.path).toContain('L100 100')
    expect(session.state.shapes.circle).toBeUndefined()
  })
  it('knows the decoded pictures the document has taken in, by id (E10.8)', async () => {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [image('i1')])
    link.handlers.images = () => [ASSET]
    const session = new SlideSession(() => link)
    await session.open()
    expect(session.state.images[ASSET.id]).toEqual(ASSET)
    const o = session.slideObjects('s1')[0]!
    expect(o.ref).toBe(ASSET.id)
    expect(o.imported).toEqual(IMPORT)
  })
})

describe('what the server tells', () => {
  it('adds and changes objects, in the stacking order it sends', async () => {
    // the server sends a slide's objects and its stack front first (D1740); the slide paints them back to front
    const { link, session, state } = await opened([text('b'), text('a')])
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [text('c')], removed: [], order: ['c', 'b', 'a'] })
    expect(session.slideObjects('s1').map((o) => o.id)).toEqual(['a', 'b', 'c'])
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [text('a', { anchor: { kind: 'slide', holder: 's1', x: 7, y: 100 } })], removed: [], order: ['c', 'b', 'a'] })
    expect(session.slideObjects('s1')[0]!.anchor.x).toBe(7)
    expect(state.slides[0]!.objects).toBe(3)
  })
  it('takes objects away', async () => {
    const { link, session, state } = await opened([text('a'), text('b')])
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [], removed: ['a'], order: ['b'] })
    expect(session.slideObjects('s1').map((o) => o.id)).toEqual(['b'])
    expect(state.objects.a).toBeUndefined()
    expect(state.slides[0]!.objects).toBe(1)
  })
  it('follows a style change, so a palette role reaches the slide without reopening it', async () => {
    // Found by driving a real browser: the styles were requested once at open and never again, so a colleague's
    // style change — and `set_role`, which recolours every style that named the role — did nothing visible here.
    const { link, state } = await opened([text('a')])
    const recoloured = { ...SHAPE_STYLE, resolved: { color: '#1f1a33', fill: 'rgba(0, 128, 128, 0.14)' } }
    link.push('styles', { type: 'styles', styles: [BODY, recoloured] })
    expect(state.styles['plain-shape']!.resolved.fill).toBe('rgba(0, 128, 128, 0.14)')
    expect(state.styles['plain-shape']!.computed.fill).toBe('@accent/14')
  })
  it('keeps the palette the server sends, roles and readings alike', async () => {
    const { link, state } = await opened()
    link.push('palette', { type: 'palette', roles: [{ id: 'accent', name: 'Accent', purpose: '', colour: '#008080' }], readings: [] })
    expect(state.palette!.roles[0]!.colour).toBe('#008080')
  })
  it('learns and forgets outlines', async () => {
    const { link, state } = await opened()
    link.push('shape', { type: 'shape', id: 'circle', definition: CIRCLE })
    expect(state.shapes.circle!.aspect).toBe(1)
    link.push('shape', { type: 'shape', id: 'circle', definition: null })
    expect(state.shapes.circle).toBeUndefined()
  })
  it('learns and forgets decoded pictures (E10.8)', async () => {
    const { link, state } = await opened()
    link.push('image', { type: 'image', id: ASSET.id, asset: ASSET })
    expect(state.images[ASSET.id]!.width).toBe(20)
    link.push('image', { type: 'image', id: ASSET.id, asset: null })
    expect(state.images[ASSET.id]).toBeUndefined()
  })
  it('reloads when the slides change', async () => {
    const { link, session, state } = await opened()
    link.handlers.slides = () => [{ id: 's1', objects: 0 }, { id: 's2', objects: 0 }]
    link.push('slides', { type: 'slides' })
    await session.settled()
    expect(state.slides.map((s) => s.id)).toEqual(['s1', 's2'])
  })
  it('moves to a slide that exists when the one on screen is gone', async () => {
    const { link, session, state } = await opened()
    state.activeSlide = 's9'
    link.push('slides', { type: 'slides' })
    await session.settled()
    expect(state.activeSlide).toBe('s1')
  })
  it('drops the selection of an object that somebody else removed', async () => {
    const { link, session, state } = await opened([text('a')])
    await session.select('a')
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [], removed: ['a'], order: [] })
    expect(state.selected).toBeNull()
    await session.settled()
    expect(link.count('unlock')).toBe(1)
  })
})

describe('renaming a slide (D550)', () => {
  it('asks the server to rename the thing, against the revision it is looking at', async () => {
    const { link, session } = await opened()
    link.handlers.rename_thing = () => ({ revision: 'main:1' })
    expect(await session.renameThing('s1', 'Agenda')).toBe(true)
    expect(link.last('rename_thing')).toEqual({ id: 's1', name: 'Agenda', base: 'main:0' })
  })

  it('asks what the dialog shows about a thing, and gives name and description in one request (D1317)', async () => {
    const { link, session } = await opened()
    const details = { id: 't1', kind: 'text', name: 'Title', name_fixed: false, description: '', drawn: true, decorative: false }
    link.handlers.thing_details = () => details
    expect(await session.thingDetails('t1')).toEqual(details)
    expect(link.last('thing_details')).toEqual({ id: 't1' })
    link.handlers.name_and_describe = () => ({ revision: 'main:1', name: 'Headline', description: 'The title', decorative: false })
    expect(await session.nameAndDescribe({ id: 't1', name: 'Headline', description: 'The title', decorative: false })).toBe(true)
    expect(link.last('name_and_describe')).toEqual({ id: 't1', name: 'Headline', description: 'The title', decorative: false, base: 'main:0' })
  })
  it('asks for the fonts of the document, and takes a server that cannot say as listing none', async () => {
    const { link, session } = await opened()
    const keep = { on: false, cost: 0 }
    link.handlers.fonts_in_document = () => ({ checked: true, fonts: [{ family: 'Calibri', status: 'stand-in', stand_in: 'Carlito' }], keep_server: keep })
    expect((await session.fontsInDocument()).fonts.map((f) => f.family)).toEqual(['Calibri'])
    delete link.handlers.fonts_in_document
    expect(await session.fontsInDocument()).toEqual({ checked: false, fonts: [], keep_server: { on: false, cost: 0, kept: 0 }, imported_from: null, limits: { font: 0, document: 0 }, getting: { on: false, limit: 0, at_once: 0 } })
  })
  it('replaces a font, uses the version here and keeps the fonts of the server, each as a change of the document', async () => {
    const { link, session } = await opened()
    for (const name of ['replace_font', 'use_this_version', 'keep_server_fonts']) link.handlers[name] = () => ({ revision: 'main:1' })
    expect(await session.replaceFont('Segoe UI', 'Inter')).toBe(true)
    expect(link.last('replace_font')).toEqual({ family: 'Segoe UI', by: 'Inter', base: 'main:0' })
    expect(await session.useThisVersion('Fraunces')).toBe(true)
    expect(link.last('use_this_version')).toEqual({ family: 'Fraunces', base: 'main:0' })
    expect(await session.keepServerFonts(true)).toBe(true)
    expect(link.last('keep_server_fonts')).toEqual({ on: true, base: 'main:0' })
  })
  it('checks a font file, keeps it in the document, and gives it to the server with the sign-in (slice k)', async () => {
    const { link, session } = await opened()
    const line = { sha256: 'abc', name: 'SegoeUI.ttf', problem: null }
    link.handlers.check_font_file = () => line
    expect(await session.checkFontFile('Segoe UI', 'SegoeUI.ttf', 'AAAA')).toEqual(line)
    expect(link.last('check_font_file')).toEqual({ family: 'Segoe UI', name: 'SegoeUI.ttf', data: 'AAAA' })
    link.handlers.add_font = () => ({ revision: 'main:1' })
    expect(await session.addFont('Segoe UI', ['abc'])).toBe(true)
    expect(link.last('add_font')).toEqual({ family: 'Segoe UI', files: ['abc'], base: 'main:0' })
    link.handlers.add_font_to_server = () => ({ revision: 'main:1' })
    const asked = { family: 'Segoe UI', admin: 'token', licence: 'not stated', files: ['abc'] }
    expect(await session.addFontToServer(asked)).toBeNull()
    expect(link.last('add_font_to_server')).toEqual({ ...asked, base: 'main:0' })
  })
  it('gives the dialog the server\'s words when it does not take the sign-in, and tells nobody else', async () => {
    const { link, session } = await opened()
    link.handlers.add_font_to_server = () => {
      throw new ProtocolError('unauthorized', 'sign in as an administrator first')
    }
    const refusal = await session.addFontToServer({ family: 'Segoe UI', admin: 'old', licence: 'x' })
    expect(refusal).toEqual({ code: 'unauthorized', message: 'sign in as an administrator first' })
    expect(session.state.notice).toBeNull()
  })
  it('says no, with the server\'s words, when it refuses a name: for the dialog to show, not as a notice', async () => {
    const { link, session } = await opened()
    link.handlers.name_and_describe = () => {
      throw new ProtocolError('command_error', 'somebody else has that name')
    }
    expect(await session.nameAndDescribe({ id: 't1', name: 'Title', description: '', decorative: false })).toEqual({ refused: 'somebody else has that name' })
    expect(session.state.notice).toBeNull()
  })
  it('labels a slide by its name, or by its place while it has none', async () => {
    const { link, session } = await opened()
    expect(session.slideLabel('s1', 0)).toBe('Slide 1')
    link.handlers.slides = () => [{ id: 's1', objects: 0, name: 'Intro' }]
    link.push('thing_renamed', { type: 'thing_renamed', id: 's1', name: 'Agenda' })
    await session.settled()
    expect(session.slideLabel('s1', 0)).toBe('Agenda')
  })
})

describe('making changes', () => {
  it('adds a text box where it is told to and selects it', async () => {
    const { link, session, state } = await opened()
    link.handlers.add_object = () => {
      link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [text('o1')], removed: [], order: ['o1'] })
      return { object: 'o1', revision: 'main:1' }
    }
    expect(await session.addText({ x: 160, y: 120, w: 640, h: 140 })).toBe('o1')
    expect(link.last('add_object')).toEqual({ slide: 's1', kind: 'text', x: 160, y: 120, w: 640, h: 140, base: 'main:0' })
    expect(state.selected).toBe('o1')
    expect(link.last('lock').regions).toEqual([{ kind: 'objects', holder: 's1', ids: ['o1'] }])
  })
  it('adds a shape by the id of its outline', async () => {
    const { link, session } = await opened()
    await session.addShape('circle', { x: 10, y: 10, w: 240, h: 240 })
    expect(link.last('add_object')).toMatchObject({ kind: 'shape', shape: 'circle', w: 240, h: 240 })
  })
  it('imports a picture from disk and selects it (E10.8)', async () => {
    const { link, session, state } = await opened()
    link.handlers.add_image = () => {
      link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [image('i1')], removed: [], order: ['i1'] })
      return { object: 'i1', revision: 'main:1' }
    }
    const id = await session.addImage(
      { data: 'AA==', alt: 'a chart', sourceName: 'chart.gif', sourcePath: null },
      { x: 0, y: 0, w: 400, h: 200 },
    )
    expect(id).toBe('i1')
    expect(link.last('add_image')).toEqual({
      slide: 's1',
      data: 'AA==',
      alt: 'a chart',
      source_name: 'chart.gif',
      source_path: null,
      x: 0,
      y: 0,
      w: 400,
      h: 200,
      base: 'main:0',
    })
    expect(state.selected).toBe('i1')
  })
  it('imports a decorative picture with the mark and no words (BITV 1.1.1)', async () => {
    const { link, session } = await opened()
    await session.addImage({ data: 'AA==', alt: '', sourceName: 'rule.gif', sourcePath: null, decorative: true }, { x: 0, y: 0, w: 400, h: 200 })
    expect(link.last('add_image')).toMatchObject({ alt: '', decorative: true })
  })
  it('asks the server to size a picture from a file, and only then (D1332)', async () => {
    const { link, session } = await opened()
    await session.addImage({ data: 'AA==', alt: 'a dot', sourceName: 'dot.png', sourcePath: null, fit: true }, { x: 0, y: 0, w: 20, h: 20 })
    expect(link.last('add_image')).toMatchObject({ fit: true })
    await session.addImage({ data: 'AA==', alt: 'a dot', sourceName: 'dot.png', sourcePath: null }, { x: 0, y: 0, w: 20, h: 20 })
    expect(link.last('add_image')).not.toHaveProperty('fit')
  })
  it('does not send the decorative mark for a picture that is described', async () => {
    const { link, session } = await opened()
    await session.addImage({ data: 'AA==', alt: 'a chart', sourceName: 'chart.gif', sourcePath: null }, { x: 0, y: 0, w: 400, h: 200 })
    expect(link.last('add_image')).not.toHaveProperty('decorative')
  })
  it('describes an object, trimmed, as its own step', async () => {
    const { link, session } = await opened([text('a')])
    expect(await session.describeObject('a', '  the greeting ', false)).toBe(true)
    expect(link.last('describe_object')).toEqual({ id: 'a', description: 'the greeting', decorative: false, base: 'main:0' })
  })
  it('marks an object as decoration and sends no words with it', async () => {
    const { link, session } = await opened([text('a')])
    await session.describeObject('a', 'typed before the tick', true)
    expect(link.last('describe_object')).toEqual({ id: 'a', description: '', decorative: true, base: 'main:0' })
  })
  it('does not select anything when importing a picture failed, and says why', async () => {
    const { link, session, state } = await opened()
    link.handlers.add_image = () => {
      throw new ProtocolError('command_error', 'not a supported image')
    }
    const id = await session.addImage({ data: 'not base64', alt: 'x', sourceName: 'x.bin', sourcePath: null }, { x: 0, y: 0, w: 10, h: 10 })
    expect(id).toBeNull()
    expect(state.selected).toBeNull()
    expect(state.notice?.text).toContain('not a supported image')
  })
  it('does not select anything when adding failed, and says why', async () => {
    const { link, session, state } = await opened()
    link.handlers.add_object = () => {
      throw new ProtocolError('command_error', 'a slide holds at most 500 objects')
    }
    expect(await session.addText({ x: 0, y: 0, w: 100, h: 50 })).toBeNull()
    expect(state.selected).toBeNull()
    expect(state.notice?.text).toContain('500')
  })
  it('moves, resizes, edits and removes', async () => {
    const { link, session } = await opened([text('a')])
    expect(await session.move('a', 5, 6)).toBe(true)
    expect(link.last('move_object')).toEqual({ id: 'a', x: 5, y: 6, base: 'main:0' })
    await session.resize('a', { x: 1, y: 2, w: 300, h: 100 })
    expect(link.last('resize_object')).toEqual({ id: 'a', x: 1, y: 2, w: 300, h: 100, base: 'main:0' })
    await session.writeWords('a', 'Hello')
    expect(link.last('write_words')).toEqual({ id: 'a', text: 'Hello', base: 'main:0' })
    await session.setSnap('a', false)
    expect(link.last('set_snap')).toEqual({ id: 'a', snap: false, base: 'main:0' })
    await session.removeObject('a')
    expect(link.last('remove_object')).toEqual({ id: 'a', base: 'main:0' })
  })
  it('turns an object by sending the whole-degree turn, and is told when the server says no', async () => {
    const { link, session, state } = await opened([text('a')])
    expect(await session.rotateObject('a', 30)).toBe(true)
    expect(link.last('rotate_object')).toEqual({ id: 'a', rotation: 30, base: 'main:0' })
    link.handlers.rotate_object = () => {
      throw new ProtocolError('command_error', 'this object is too large to turn that way')
    }
    expect(await session.rotateObject('a', 45)).toBe(false)
    expect(state.notice).toMatchObject({ kind: 'error', text: 'this object is too large to turn that way' })
  })
  it('says where an object lies in its stack, and brings it to the front or sends it to the back (E10.33)', async () => {
    const { link, session } = await opened([text('c'), text('b'), text('a')]) // front first, as the server sends them
    expect(session.stackPlace('c')).toEqual({ place: 0, of: 3 })
    expect(session.stackPlace('a')).toEqual({ place: 2, of: 3 })
    expect(session.stackPlace('nothing')).toBeNull()
    expect(await session.restackObjects(['a'], 'front')).toBe(true)
    expect(link.last('restack_objects')).toEqual({ ids: ['a'], to: 'front', base: 'main:0' })
  })
  it('a colleague holding the object refuses the change and the person is told', async () => {
    const { link, session, state } = await opened([text('a')])
    link.handlers.move_object = () => {
      throw new ProtocolError('locked', 'ben is working on that')
    }
    expect(await session.move('a', 1, 1)).toBe(false)
    expect(state.notice).toMatchObject({ kind: 'warning', text: 'ben is working on that' })
  })
  it('adds a slide and shows it', async () => {
    const { session, state } = await opened()
    expect(await session.addSlide()).toBe('s2')
    expect(state.activeSlide).toBe('s2')
  })
  it('puts a picture into a picture box with put_picture, and answers the box (E10.27)', async () => {
    const { link, session } = await opened()
    link.handlers.put_picture = () => ({ revision: 'main:1' })
    const picture = { data: 'AAAA', alt: 'A tall tower', sourceName: 'tower.png', sourcePath: null }
    expect(await session.fillPictureBox('box', picture)).toBe('box')
    expect(link.last('put_picture')).toMatchObject({ id: 'box', data: 'AAAA', alt: 'A tall tower', source_name: 'tower.png', source_path: null })
  })
  it('deletes the slide shown and shows the one after it, else the one before (Edit ▸ Delete Slide)', async () => {
    const { link, session, state } = await opened()
    link.handlers.slides = () => [{ id: 's1', objects: 0 }, { id: 's2', objects: 0 }]
    await session.addSlide()
    link.push('slides', { type: 'slides' }) // as the server says after the step
    await vi.waitFor(() => expect(state.slides.map((x) => x.id)).toEqual(['s1', 's2']))
    link.handlers.remove_slide = () => ({ revision: 'main:2' })
    await session.showSlide('s1')
    expect(await session.removeSlide()).toBe(true)
    expect(link.last('remove_slide')).toMatchObject({ slide: 's1' })
    expect(state.activeSlide).toBe('s2')
    link.handlers.remove_slide = () => {
      throw new ProtocolError('command_error', 'A presentation keeps at least one slide.')
    }
    expect(await session.removeSlide('s2')).toBe(false)
    expect(state.notice).toMatchObject({ text: 'A presentation keeps at least one slide.' })
  })
  it('moves a slide to a place, the slide shown staying shown, and says no to a place it has already (E10.1, D2222)', async () => {
    const { link, session, state } = await opened()
    link.handlers.slides = () => [{ id: 's1', objects: 0 }, { id: 's2', objects: 0 }, { id: 's3', objects: 0 }]
    link.push('slides', { type: 'slides' })
    await vi.waitFor(() => expect(state.slides.map((x) => x.id)).toEqual(['s1', 's2', 's3']))
    link.handlers.move_slide = () => ({ revision: 'main:2' })
    await session.showSlide('s2')
    expect(await session.moveSlide('s2', 'end')).toBe(true)
    expect(link.last('move_slide')).toMatchObject({ slide: 's2', at: 2 })
    expect(await session.moveSlide('s2', 'start')).toBe(true)
    expect(link.last('move_slide')).toMatchObject({ slide: 's2', at: 0 })
    expect(await session.moveSlide('s3', 'left')).toBe(true)
    expect(link.last('move_slide')).toMatchObject({ slide: 's3', at: 1 })
    expect(await session.moveSlide('s1', 'right')).toBe(true)
    expect(link.last('move_slide')).toMatchObject({ slide: 's1', at: 1 })
    expect(state.activeSlide).toBe('s2')
    const asked = link.count('move_slide')
    expect(await session.moveSlide('s1', 'left')).toBe(false) // the first already: nothing is asked
    expect(await session.moveSlide('s2', 1)).toBe(false) // where it is
    expect(await session.moveSlide('nope', 0)).toBe(false)
    expect(link.count('move_slide')).toBe(asked)
  })
})

describe('several objects at once (E10.34, D1745)', () => {
  it('holds every object chosen, as one hold, and only one of them is "the" selected object', async () => {
    const { link, session, state } = await opened([text('a'), text('b'), text('c')])
    await session.select('a')
    expect(state.selected).toBe('a')
    await session.toggle('c')
    expect(state.selection).toEqual(['a', 'c'])
    expect(state.selected).toBeNull()
    expect(link.last('lock').regions).toEqual([{ kind: 'objects', holder: 's1', ids: ['a', 'c'] }])
    await session.toggle('a')
    expect(state.selection).toEqual(['c'])
    expect(state.selected).toBe('c')
  })
  it('chooses several at once, and nothing when a colleague holds one of them', async () => {
    const { link, session, state } = await opened([text('a'), text('b')])
    await session.selectMany(['a', 'b'])
    expect(state.selection).toEqual(['a', 'b'])
    link.handlers.lock = () => {
      throw new ProtocolError('locked', 'ben is working on that')
    }
    await session.selectMany(['b'])
    expect(state.selection).toEqual([])
    expect(state.notice?.text).toBe('ben is working on that')
  })
  it('lets go of an object of the selection that somebody removed, and keeps the rest', async () => {
    const { link, session, state } = await opened([text('a'), text('b'), text('c')])
    await session.selectMany(['a', 'b'])
    link.push('objects', { type: 'objects', holder: 's1', layer: 's1', changed: [], removed: ['a'], order: ['b', 'c'] })
    await vi.waitFor(() => expect(state.selection).toEqual(['b']))
    expect(state.selected).toBe('b')
  })
  it('moves, removes and arranges the selection, each as one request', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    expect(await session.moveMany([{ id: 'a', x: 10, y: 20 }, { id: 'b', x: 30, y: 40 }])).toBe(true)
    expect(link.last('move_objects')).toEqual({ moves: [{ id: 'a', x: 10, y: 20 }, { id: 'b', x: 30, y: 40 }], base: 'main:0' })
    expect(await session.removeObjects(['a', 'b'])).toBe(true)
    expect(link.last('remove_objects')).toEqual({ ids: ['a', 'b'], base: 'main:0' })
    expect(await session.restackObjects(['a', 'b'], 'back')).toBe(true)
    expect(link.last('restack_objects')).toEqual({ ids: ['a', 'b'], to: 'back', base: 'main:0' })
  })
  it('aligns the selection as one request that names the edge (E10.37)', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    expect(await session.alignMany([{ id: 'a', x: 10, y: 20 }], 'top')).toBe(true)
    expect(link.last('align_objects')).toEqual({ moves: [{ id: 'a', x: 10, y: 20 }], edge: 'top', base: 'main:0' })
  })

  it('distributes the selection as one request that names the direction, and the gap if it is fixed (E10.37)', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    expect(await session.distributeMany([{ id: 'a', x: 10, y: 20 }], 'across', null)).toBe(true)
    expect(link.last('distribute_objects')).toEqual({ moves: [{ id: 'a', x: 10, y: 20 }], axis: 'across', base: 'main:0' })
    expect(await session.distributeMany([{ id: 'a', x: 10, y: 40 }], 'down', 20)).toBe(true)
    expect(link.last('distribute_objects')).toEqual({ moves: [{ id: 'a', x: 10, y: 40 }], axis: 'down', gap: 20, base: 'main:0' })
  })

  it('makes the selection alike as one request that names the measure (E10.37)', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    expect(await session.sizeMany([{ id: 'a', w: 100, h: 50 }], 'width')).toBe(true)
    expect(link.last('size_objects')).toEqual({ sizes: [{ id: 'a', w: 100, h: 50 }], measure: 'width', base: 'main:0' })
  })

  it('stacks, docks, swaps, fills and stretches as one request each (E10.37, D2505–D2508)', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    expect(await session.stackMany([{ id: 'a', x: 1, y: 2 }], 'across')).toBe(true)
    expect(link.last('stack_objects')).toEqual({ moves: [{ id: 'a', x: 1, y: 2 }], axis: 'across', base: 'main:0' })
    expect(await session.dockMany([{ id: 'a', x: 1, y: 2 }], 'down')).toBe(true)
    expect(link.last('dock_objects')).toEqual({ moves: [{ id: 'a', x: 1, y: 2 }], axis: 'down', base: 'main:0' })
    const swap = [{ id: 'a', x: 1, y: 2 }, { id: 'b', x: 3, y: 4 }]
    expect(await session.swapMany(swap)).toBe(true)
    expect(link.last('swap_objects')).toEqual({ moves: swap, base: 'main:0' })
    expect(await session.fillMany([{ id: 'a', x: 1, y: 2, w: 30, h: 40 }], 'down')).toBe(true)
    expect(link.last('fill_objects')).toEqual({ frames: [{ id: 'a', x: 1, y: 2, w: 30, h: 40 }], axis: 'down', base: 'main:0' })
    expect(await session.stretchMany([{ id: 'a', x: 1, y: 2, w: 30, h: 40 }], 'across')).toBe(true)
    expect(link.last('stretch_objects')).toEqual({ frames: [{ id: 'a', x: 1, y: 2, w: 30, h: 40 }], axis: 'across', base: 'main:0' })
  })
})

describe('groups (E10.34, D1747)', () => {
  it('makes a group of the selection and selects it; ungroup selects its members again', async () => {
    const { link, session, state } = await opened([text('a'), text('b')])
    await session.selectMany(['a', 'b'])
    expect(await session.group(['a', 'b'])).toBe('g1')
    expect(link.last('group_objects')).toEqual({ ids: ['a', 'b'], base: 'main:0' })
    expect(state.selection).toEqual(['g1'])
    state.order.g1 = ['a', 'b']
    expect(await session.ungroup('g1')).toBe(true)
    expect(link.last('ungroup_object')).toEqual({ id: 'g1', base: 'main:0' })
    expect(state.selection).toEqual(['a', 'b'])
  })
})

describe('the Objects here list (E10.33, E10.34, D1742, D1750)', () => {
  it('puts rows in order, makes or joins a group by a drop, and takes a member out', async () => {
    const { link, session, state } = await opened([text('a'), text('b')])
    expect(await session.reorderObjects(['b', 'a'])).toBe(true)
    expect(link.last('reorder_objects')).toEqual({ ids: ['b', 'a'], base: 'main:0' })
    expect(await session.dropObject('a', 'b')).toEqual({ group: 'g2', joined: null })
    expect(await session.dropObject('a', 'g1')).toEqual({ group: null, joined: 'g1' })
    expect(link.last('drop_object')).toEqual({ id: 'a', on: 'g1', base: 'main:0' })
    expect(await session.takeOutObject('a')).toEqual({ gone: null })
    expect(await session.takeOutObject('last')).toEqual({ gone: 'g1' })
    session.notice('Group 1 made', 'info', [{ label: 'Undo', run: () => undefined }])
    expect(state.notice?.actions?.map((a) => a.label)).toEqual(['Undo'])
    session.notice('plain')
    expect(state.notice && 'actions' in state.notice).toBe(false)
  })
  it('says nothing was made where the server refused the drop', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    link.handlers.drop_object = () => {
      throw new ProtocolError('command_error', 'These objects cannot be dropped on each other.')
    }
    link.handlers.take_out_object = () => {
      throw new ProtocolError('command_error', 'Only a member of a group can be taken out of it.')
    }
    expect(await session.dropObject('a', 'b')).toBeNull()
    expect(await session.takeOutObject('a')).toBeNull()
    expect(session.state.notice?.text).toBe('Only a member of a group can be taken out of it.')
  })
})

describe('selecting', () => {
  it('holds the selected object so that nobody else changes it, and lets go of it', async () => {
    const { link, session, state } = await opened([text('a'), text('b')])
    await session.select('a')
    expect(state.selected).toBe('a')
    expect(link.last('lock').regions).toEqual([{ kind: 'objects', holder: 's1', ids: ['a'] }])
    await session.select(null)
    expect(state.selected).toBeNull()
    expect(link.count('unlock')).toBe(1)
  })
  it('does not ask twice for the same object', async () => {
    const { link, session } = await opened([text('a')])
    await session.select('a')
    await session.select('a')
    expect(link.count('lock')).toBe(1)
  })
  it('does not keep a selection that a colleague holds', async () => {
    const { link, session, state } = await opened([text('a')])
    link.handlers.lock = () => {
      throw new ProtocolError('locked', 'ben is working on that')
    }
    await session.select('a')
    expect(state.selected).toBeNull()
    expect(state.notice?.text).toBe('ben is working on that')
  })
  it('only looks, for a viewer: the object is shown to the others without holding it', async () => {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('a')])
    link.welcome = { ...WELCOME, role: 'viewer' }
    link.handlers.lock = () => {
      throw new ProtocolError('forbidden', 'lock needs the editor role')
    }
    const session = new SlideSession(() => link)
    await session.open()
    await session.select('a')
    expect(session.state.selected).toBe('a')
    expect(link.count('lock')).toBe(0)
    expect(link.last('presence').regions).toEqual([{ kind: 'objects', holder: 's1', ids: ['a'] }])
    expect(session.state.notice?.text ?? null).toBeNull()
  })
  it('tells which objects colleagues have selected', async () => {
    const { link, session } = await opened([text('a'), text('b')])
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [{ kind: 'objects', holder: 's1', ids: ['b'] }], locked: true } })
    expect(session.selectedByOthers('s1')).toEqual([{ id: 'b', user: 'ben', locked: true }])
    expect(session.selectedByOthers('s2')).toEqual([])
  })
  it('lets go of the selection when another slide is shown', async () => {
    const { link, session, state } = await opened([text('a')])
    link.handlers.slides = () => [{ id: 's1', objects: 1 }, { id: 's2', objects: 0 }]
    link.push('slides', { type: 'slides' })
    await session.settled()
    await session.select('a')
    await session.showSlide('s2')
    expect(state.activeSlide).toBe('s2')
    expect(state.selected).toBeNull()
    expect(link.count('unlock')).toBe(1)
  })
  it('stops showing where I am when nothing is selected', async () => {
    const { link, session } = await opened([text('a')])
    await session.select('a')
    await session.select(null)
    expect(link.last('presence').regions).toEqual([])
  })
})


describe('speaker notes and planned times (D342, D343)', () => {
  async function planned() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link)
    link.handlers.slides = () => [
      { id: 's1', objects: 0, seconds: 120, has_notes: true },
      { id: 's2', objects: 0, seconds: null, has_notes: false },
      { id: 's3', objects: 0, seconds: 30, has_notes: false },
    ]
    link.handlers.slide = ({ slide }) => ({
      revision: 'main:0',
      slide,
      objects: [],
      notes: slide === 's1' ? 'Open with **the story**' : '',
      seconds: { s1: 120, s2: null, s3: 30 }[slide as string],
    })
    link.handlers.set_slide_notes = () => ({ revision: 'main:3' })
    link.handlers.set_slide_time = () => ({ revision: 'main:4' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads the notes and the planned time of every slide', async () => {
    const { session } = await planned()
    expect(session.notesOf('s1')).toBe('Open with **the story**')
    expect(session.notesOf('s2')).toBe('')
    expect(session.secondsOf('s1')).toBe(120)
    expect(session.secondsOf('s2')).toBeNull()
  })
  it('adds up the planned times, and says how many slides have none', async () => {
    const { session } = await planned()
    expect(session.plan()).toEqual({ seconds: 150, planned: 2, unplanned: 1 })
  })
  it('follows a colleague who changes notes or a time', async () => {
    const { link, session } = await planned()
    link.push('slide_notes', { type: 'slide_notes', slide: 's2', notes: 'now there are some' })
    link.push('slide_time', { type: 'slide_time', slide: 's2', seconds: 45 })
    expect(session.notesOf('s2')).toBe('now there are some')
    expect(session.secondsOf('s2')).toBe(45)
    link.push('slide_notes', { type: 'slide_notes', slide: 's1', notes: '' })
    link.push('slide_time', { type: 'slide_time', slide: 's1', seconds: null })
    expect(session.notesOf('s1')).toBe('')
    expect(session.secondsOf('s1')).toBeNull()
    expect(session.plan()).toEqual({ seconds: 75, planned: 2, unplanned: 1 })
  })
  it('sends changed notes against the revision it knows', async () => {
    const { link, session } = await planned()
    expect(await session.setNotes('s2', 'Remember the demo')).toBe(true)
    expect(link.last('set_slide_notes')).toEqual({ slide: 's2', notes: 'Remember the demo', base: 'main:0' })
  })
  it('sends a planned time, and null to clear it', async () => {
    const { link, session } = await planned()
    expect(await session.setTime('s2', 90)).toBe(true)
    expect(link.last('set_slide_time')).toEqual({ slide: 's2', seconds: 90, base: 'main:0' })
    expect(await session.setTime('s1', null)).toBe(true)
    expect(link.last('set_slide_time')).toEqual({ slide: 's1', seconds: null, base: 'main:0' })
  })
  it('does not ask a viewer\'s server to change anything', async () => {
    const { link, session, state } = await planned()
    state.me.role = 'viewer'
    expect(await session.setNotes('s1', 'x')).toBe(false)
    expect(await session.setTime('s1', 5)).toBe(false)
    expect(link.count('set_slide_notes') + link.count('set_slide_time')).toBe(0)
  })
  it('copes with a server that does not know notes or times', async () => {
    const { session } = await opened()
    expect(session.notesOf('s1')).toBe('')
    expect(session.secondsOf('s1')).toBeNull()
    expect(session.plan()).toEqual({ seconds: 0, planned: 0, unplanned: 1 })
  })
})

describe('references to things on slides (E5.20, D551)', () => {
  const named = (id: string, name: string, slide = 's1') => text(id, { name, anchor: { kind: 'slide', holder: slide, x: 100, y: 100 } })

  it('offers the named things on the slide in sight, and the slide itself', async () => {
    const { link, session } = await opened([named('t1', 'Title'), text('t2')])
    link.handlers.slides = () => [{ id: 's1', objects: 2, name: 'Intro' }]
    await session.open()
    const offered = await session.thingsToReference()
    expect(offered.map((t) => [t.name, t.kind])).toEqual([
      ['Intro', 'slide'],
      ['Title', 'text'],
    ])
    expect(await session.unnamedInView()).toBe(1)
  })
  it('takes a reference to a thing on another slide by showing that slide, and back', async () => {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [named('t1', 'Title'), named('t9', 'Chart on two', 's2')])
    link.handlers.slides = () => [
      { id: 's1', objects: 1, name: 'One' },
      { id: 's2', objects: 1, name: 'Two' },
    ]
    link.handlers.slide = ({ slide }: any) => ({
      revision: 'main:0',
      slide,
      objects: slide === 's1' ? [named('t1', 'Title')] : [named('t9', 'Chart on two', 's2')],
    })
    const session = new SlideSession(() => link)
    await session.open()
    expect(session.state.activeSlide).toBe('s1')
    await session.goToThing('t9')
    expect(session.state.activeSlide).toBe('s2')
    expect(session.state.pointed).toEqual({ id: 't9', holder: 's2' })
    expect(session.state.wayBack).toEqual({ holder: 's1', anchor: null })
    session.goBack()
    expect(session.state.activeSlide).toBe('s1')
    expect(session.state.wayBack).toBeNull()
  })

  describe('the way back (D1312)', () => {
    const two = async () => {
      const link = new FakeServer('creates', { welcome: WELCOME })
      server(link, [named('t1', 'Title'), named('t9', 'Chart on two', 's2')])
      link.handlers.slides = () => [
        { id: 's1', objects: 1, name: 'One' },
        { id: 's2', objects: 1, name: 'Two' },
      ]
      link.handlers.slide = ({ slide }: any) => ({
        revision: 'main:0',
        slide,
        objects: slide === 's1' ? [named('t1', 'Title')] : [named('t9', 'Chart on two', 's2')],
      })
      const session = new SlideSession(() => link)
      await session.open()
      return session
    }
    beforeEach(() => vi.useFakeTimers())
    afterEach(() => vi.useRealTimers())

    it('outlives the mark on the thing, and goes only when it is used', async () => {
      const session = await two()
      await session.goToThing('t9')
      vi.advanceTimersByTime(POINT_MS + 10)
      expect(session.state.pointed).toBeNull()
      expect(session.state.wayBack).toEqual({ holder: 's1', anchor: null })
    })
    it('is kept even when the view does not move, with the place the view reports', async () => {
      const session = await two()
      session.setAnchorProvider(() => 'top-of-s1')
      await session.goToThing('t1')
      expect(session.state.wayBack).toEqual({ holder: 's1', anchor: 'top-of-s1' })
    })
    it('is taken afresh by the next jump, so that it leads to where the person was last', async () => {
      const session = await two()
      await session.goToThing('t9')
      await session.goToThing('t1')
      expect(session.state.wayBack).toEqual({ holder: 's2', anchor: null })
    })
    it('asks the view to scroll to the place it was, once, when used', async () => {
      const session = await two()
      session.setAnchorProvider(() => 'top-of-s1')
      await session.goToThing('t9')
      session.goBack()
      expect(session.state.scrollBack).toEqual({ anchor: 'top-of-s1', nonce: 1 })
      await session.goToThing('t9')
      session.goBack()
      expect(session.state.scrollBack?.nonce).toBe(2)
    })
    it('goes when the person starts to type or clicks into the text', async () => {
      const session = await two()
      await session.goToThing('t9')
      session.clearBack()
      expect(session.state.wayBack).toBeNull()
      expect(session.state.activeSlide).toBe('s2')
    })
    it('does nothing when there is no way back', async () => {
      const session = await two()
      session.goBack()
      expect(session.state.activeSlide).toBe('s1')
      expect(session.state.scrollBack).toBeNull()
    })
  })
  it('shows the name a thing has now, and knows a thing that is gone', async () => {
    const { link, session } = await opened([named('t1', 'Title')])
    link.handlers.slides = () => [{ id: 's1', objects: 1, name: 'Intro' }]
    await session.open()
    link.push('thing_renamed', { type: 'thing_renamed', id: 't1', name: 'Headline' })
    expect(session.nameOf('t1')).toBe('Headline')
    expect(session.isGone('t1')).toBe(false)
    expect(session.isGone('long-gone')).toBe(true)
  })
})

describe('lists in text boxes (E9.21, E9.22)', () => {
  const NUMBERS = { id: 'numbers', name: 'Numbers', kind: 'number', indent: 2, gap: 0.25, levels: [] }
  const item = (id: string, list: string, level = 0) => text(id, { paragraph: { ...paragraph(id, id), item: { list, level } } })
  async function listed(objects: any[]) {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, objects)
    link.handlers.lists = () => ({ lists: [{ id: 'l1', scheme: 'numbers', start: 1, name: null }, { id: 'l2', scheme: 'numbers', start: 1, name: null }], schemes: [NUMBERS], labels: { a: { marker: '1.', path: [1], number: '1' }, b: { marker: 'a.', path: [1, 1], number: '1.a' } } })
    for (const method of ['make_list', 'indent_item', 'continue_list', 'list_start', 'number_headings']) link.handlers[method] = () => ({ revision: 'main:3' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads the lists, the schemes and the markers, and draws a box’s marker moved in by its level', async () => {
    const { session } = await listed([item('a', 'l1'), item('b', 'l1', 1), text('c')])
    expect(session.markOf('a')).toEqual({ marker: '1.', indent: 0 })
    expect(session.markOf('b')).toEqual({ marker: 'a.', indent: 2 })
    expect(session.markOf('c')).toBeNull()
  })

  it('follows the labels the server tells, and takes one away when it says none', async () => {
    const { link, session } = await listed([item('a', 'l1'), text('t')])
    link.push('labels', { type: 'labels', labels: { a: null, t: { marker: '1', path: [1], number: '1' } } })
    expect(session.markOf('a')).toBeNull()
    expect(session.markOf('t')).toEqual({ marker: '1', indent: 0 }) // a numbered title is not moved in
  })

  it('asks for the selected box to be made an item, and may continue a list only from its first box', async () => {
    const { link, session, state } = await listed([item('a', 'l1'), item('b', 'l2'), text('c')])
    state.selected = 'c'
    expect(session.canList()).toBe(true)
    await session.makeList('numbers')
    expect(link.last('make_list')).toMatchObject({ paragraphs: ['c'], scheme: 'numbers' })
    state.selected = 'b'
    expect(session.canContinue()).toBe(true)
    state.selected = 'a'
    expect(session.canContinue()).toBe(false)
    await session.numberHeadings(true)
    expect(link.last('number_headings')).toMatchObject({ on: true })
  })
})

describe('agendas (E9.31)', () => {
  const TOC = { kind: 'toc', first: 1, last: 1, numbers: true, places: true, leader: 'dots' }
  const agenda = (id: string) => text(id, { paragraph: { ...paragraph(id), generated: TOC } })
  const line = (target: string, words: string, place: string) => ({ target, level: 1, number: null, text: words, style: 'slide-agenda', place })
  async function withAgenda(objects: any[]) {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, objects)
    link.handlers.contents = () => ({ revision: 'main:0', entries: { ag: [line('t1', 'Why', '1')] } })
    link.handlers.insert_agenda = () => ({ object: 'ag2', revision: 'main:1' })
    link.handlers.set_contents = () => ({ revision: 'main:2' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads the lines of every agenda, follows the server’s, and tells an agenda from a text box', async () => {
    const { link, session } = await withAgenda([agenda('ag'), text('t1')])
    expect(session.agendaOf('ag')?.map((e) => e.text)).toEqual(['Why'])
    expect(session.agendaOf('t1')).toBeNull()
    link.push('generated', { type: 'generated', paragraph: 'ag', entries: [line('t1', 'Why', '1'), line('t2', 'How', '2')] })
    expect(session.agendaOf('ag')?.map((e) => e.place)).toEqual(['1', '2'])
    link.push('generated', { type: 'generated', paragraph: 'ag', entries: null })
    expect(session.agendaOf('ag')).toEqual([])
  })

  it('puts an agenda on the slide shown and sends other options', async () => {
    const { link, session } = await withAgenda([agenda('ag')])
    await session.insertAgenda()
    expect(link.last('insert_agenda')).toMatchObject({ slide: 's1' })
    await session.setContents('ag', { ...TOC, numbers: false } as any)
    expect(link.last('set_contents')).toMatchObject({ paragraph: 'ag', options: { numbers: false } })
  })

  it('an older server without agendas shows none', async () => {
    const { session } = await opened([text('t1')])
    expect(session.state.agendas).toEqual({})
  })
})

describe('references in the words of text boxes (step H)', () => {
  async function referring() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    const words = { ...paragraph('a', 'see ￼'), fields: [{ kind: 'ref', target: 't2', show: 'page' }] }
    server(link, [text('a', { paragraph: words }), text('t2')])
    link.handlers.fields = () => ({ revision: 'main:0', fields: { a: [{ text: '2', state: 'ok' }] } })
    link.handlers.reference_targets = () => [{ id: 't2', kind: 'heading', level: 1, number: null, text: 'Results', name: null }]
    link.handlers.insert_reference = () => ({ revision: 'main:1' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads and follows what the references read as, and finds the first one of a box', async () => {
    const { link, session, state } = await referring()
    expect(state.referenced.a).toEqual([{ text: '2', state: 'ok' }])
    expect(session.referenceIn('a')).toMatchObject({ field: { target: 't2' }, shown: { text: '2' } })
    expect(session.referenceIn('t2')).toBeNull()
    link.push('fields', { type: 'fields', paragraph: 'a', fields: [{ text: '3', state: 'ok' }] })
    expect(state.referenced.a).toEqual([{ text: '3', state: 'ok' }])
  })

  it('lists the targets and puts a reference into a box at an offset of its words', async () => {
    const { link, session } = await referring()
    expect((await session.referenceTargets()).map((t) => t.id)).toEqual(['t2'])
    await session.insertReference('a', 99, 't2', 'text')
    expect(link.last('insert_reference')).toMatchObject({ paragraph: 'a', offset: 5, target: 't2', show: 'text' })
  })
})

describe('what lies under a slide: the objects of its layout (E10.27, D1546)', () => {
  const onLayout = (id: string, extra: object = {}) => text(id, { anchor: { kind: 'slide', holder: 'l1', x: 0, y: 780 }, ...extra })
  async function layered() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    link.handlers.slides = () => [{ id: 's1', objects: 1 }, { id: 's2', objects: 0 }]
    // `under` is back to front, as the server paints it; s2 follows the basic layout, which has nothing on it
    link.handlers.slide = ({ slide }) =>
      slide === 's1'
        ? { revision: 'main:0', slide, layout: 'l1', under: [onLayout('footer'), onLayout('logo')], objects: [text('t1')] }
        : { revision: 'main:0', slide, layout: 'basic', under: [], objects: [] }
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads the layout of each slide and what lies under it, back to front, apart from the slide\'s own objects', async () => {
    const { session, state } = await layered()
    expect(state.layoutOf).toEqual({ s1: 'l1', s2: 'basic' })
    expect(session.underOf('s1').map((o) => o.id)).toEqual(['footer', 'logo'])
    expect(session.underOf('s2')).toEqual([])
    expect(session.slideObjects('s1').map((o) => o.id)).toEqual(['t1'])
  })

  it('keeps the layout in the order it paints when the layout is read whole, front first like a slide', async () => {
    // a band and a mark on it: the mark was added later and lies in front; read the other way round, the band hides it
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    link.handlers.slides = () => [{ id: 's1', objects: 1 }]
    link.handlers.slide = ({ slide }) => ({ revision: 'main:0', slide, layout: 'l1', under: [onLayout('band'), onLayout('mark')], objects: [text('t1')] })
    link.handlers.layout = ({ layout }) => ({ revision: 'main:0', layout, objects: [onLayout('mark'), onLayout('band')] })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    expect(session.underOf('s1').map((o) => o.id)).toEqual(['band', 'mark'])
  })

  it('follows the edits of the layout, and leaves its placeholders out: they are only places to fill', async () => {
    const { link, session } = await layered()
    const title = onLayout('title', { anchor: { kind: 'slide', holder: 'l1', x: 80, y: 40, purpose: 'Title' } })
    link.push('objects', { type: 'objects', holder: 'l1', layer: 'l1', changed: [title, onLayout('footer', { anchor: { kind: 'slide', holder: 'l1', x: 9, y: 780 } })], removed: ['logo'], order: ['title', 'footer'] })
    expect(session.underOf('s1').map((o) => o.id)).toEqual(['footer'])
    expect(session.underOf('s1')[0]!.anchor.x).toBe(9)
  })

  it('gives the content area of a slide: the box around its layout\'s placeholders, none for the basic layout (D2509)', async () => {
    const { link, session } = await layered()
    expect(session.contentAreaOf('s1')).toBeNull() // only a footer and a logo: no placeholder
    const title = onLayout('title', { anchor: { kind: 'slide', holder: 'l1', x: 80, y: 40, purpose: 'Title' } })
    const body = onLayout('body', { anchor: { kind: 'slide', holder: 'l1', x: 100, y: 200, purpose: 'Body' }, w: 1400, h: 600 })
    link.push('objects', { type: 'objects', holder: 'l1', layer: 'l1', changed: [title, body], removed: [], order: ['title', 'body', 'footer', 'logo'] })
    // the title is 400 by 120 at (80, 40); the body 1400 by 600 at (100, 200)
    expect(session.contentAreaOf('s1')).toEqual({ x: 80, y: 40, w: 1420, h: 760 })
    expect(session.contentAreaOf('s2')).toBeNull()
  })

  it('draws another layout under a slide that comes to follow it, asking for what it does not know yet', async () => {
    const { link, session, state } = await layered()
    link.handlers.slide = ({ slide }) => ({ revision: 'main:1', slide, layout: 'l2', under: [text('band', { anchor: { kind: 'slide', holder: 'l2', x: 0, y: 0 } })], objects: [] })
    link.push('slide_layout', { type: 'slide_layout', slide: 's2', layout: 'l2' })
    await vi.waitFor(() => expect(session.underOf('s2').map((o) => o.id)).toEqual(['band']))
    expect(state.layoutOf.s2).toBe('l2')
    const asked = link.count('slide')
    link.push('slide_layout', { type: 'slide_layout', slide: 's1', layout: 'l2' })
    expect(session.underOf('s1').map((o) => o.id)).toEqual(['band'])
    expect(link.count('slide')).toBe(asked) // known already: not asked again
  })

  it('does not offer the objects of a layout as things of the presentation to refer to', async () => {
    const { link, session } = await layered()
    link.push('objects', { type: 'objects', holder: 'l1', layer: 'l1', changed: [onLayout('footer', { name: 'Footer' })], removed: [], order: ['logo', 'footer'] })
    expect((await session.thingsToReference()).map((x) => x.id)).not.toContain('footer')
  })

  it('paints a slide over what lies under it: the show and print draw both', async () => {
    const { session } = await layered()
    expect(session.paintedObjects('s1').map((o) => o.id)).toEqual(['footer', 'logo', 't1'])
  })

  it('changes a logo of the layout on the slide shown with the slide named, and selects its copy on the slide\'s own layout then (E10.5)', async () => {
    const { link, session, state } = await layered()
    await session.showSlide('s1')
    expect(session.fromLayout('logo')).toBe(true)
    expect(session.fromLayout('t1')).toBe(false)
    const copy = text('logo-2', { anchor: { kind: 'slide', holder: 'l2', x: 40, y: 700, copied_from: 'logo' } })
    link.handlers.slide = ({ slide }) => ({ revision: 'main:1', slide, layout: 'l2', under: [onLayout('footer-2'), copy], objects: [text('t1')] })
    link.handlers.move_object = () => {
      link.push('slide_layout', { type: 'slide_layout', slide: 's1', layout: 'l2' })
      return { revision: 'main:1' }
    }
    await session.select('logo')
    expect(await session.move('logo', 40, 700)).toBe(true)
    expect(link.last('move_object')).toMatchObject({ id: 'logo', x: 40, y: 700, slide: 's1' })
    await vi.waitFor(() => expect(state.selected).toBe('logo-2'))
    await session.rotateObject('logo-2', 10)
    expect(link.last('rotate_object')).toMatchObject({ id: 'logo-2', rotation: 10, slide: 's1' })
    await session.removeObject('t1')
    expect(link.last('remove_object')).toEqual(expect.not.objectContaining({ slide: expect.anything() }))
  })

  it('writes the words of a footer of the layout for the slide shown only, when the person leaves the box (E10.5)', async () => {
    const { link, session } = await layered()
    await session.showSlide('s1')
    link.handlers.write_words = () => ({ revision: 'main:1' })
    await session.writeWords('footer', 'Acme 2027')
    expect(link.last('write_words')).toMatchObject({ id: 'footer', text: 'Acme 2027', slide: 's1' })
    await session.writeWords('t1', 'Results')
    expect(link.last('write_words')).toEqual(expect.not.objectContaining({ slide: expect.anything() }))
  })

  it('never selects a logo of the layout together with other objects: one change, one offer (E10.5)', async () => {
    const { session, state } = await layered()
    await session.showSlide('s1')
    await session.select('t1')
    await session.toggle('logo')
    expect(state.selection).toEqual(['logo'])
    await session.toggle('t1')
    expect(state.selection).toEqual(['t1'])
  })
})

describe('editing a layout (E10.27, D1545-D1547)', () => {
  const at = (holder: string, extra: object = {}) => ({ kind: 'slide', holder, x: 80, y: 40, ...extra })
  const title = () => text('title', { anchor: at('l1', { purpose: 'Title' }), paragraph: paragraph('title', 'Click to add a title') })
  const footer = () => text('footer', { anchor: at('l1', { y: 780 }) })
  const LAYOUTS = [
    { id: 'basic', name: 'Basic', purpose: '', origin: 'builtin', hidden: false, slides: 1 },
    { id: 'l1', name: 'Two lists', purpose: 'Compare two things', origin: 'document', hidden: false, slides: 1 },
  ]
  async function editable() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    link.handlers.slides = () => [{ id: 's1', objects: 1 }, { id: 's2', objects: 0 }]
    link.handlers.slide = ({ slide }) =>
      slide === 's1'
        ? { revision: 'main:0', slide, layout: 'l1', under: [footer()], objects: [text('t1', { anchor: at('s1', { bound_to_placeholder: 'title' }), paragraph: paragraph('t1') })] }
        : { revision: 'main:0', slide, layout: 'basic', under: [], objects: [] }
    link.handlers.layouts = () => LAYOUTS
    // front first, as the server reads a layout and a slide (D1740)
    link.handlers.layout = ({ layout }) => ({ revision: 'main:0', layout, ...LAYOUTS.find((l) => l.id === layout), objects: layout === 'l1' ? [title(), footer()] : [] })
    link.handlers.add_placeholder = () => ({ object: 'p9', revision: 'main:1' })
    link.handlers.mark_placeholder = () => ({ revision: 'main:1' })
    link.handlers.unmark_placeholder = () => ({ revision: 'main:1' })
    link.handlers.describe_layout = () => ({ revision: 'main:1' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('loads the layouts, and each layout a slide follows with its placeholders, which are not drawn under the slide', async () => {
    const { session, state } = await editable()
    expect(state.layouts.map((l) => l.name)).toEqual(['Basic', 'Two lists'])
    expect(session.slideObjects('l1').map((o) => o.id)).toEqual(['footer', 'title'])
    expect(session.underOf('s1').map((o) => o.id)).toEqual(['footer'])
    expect(session.placeholderOf('t1')?.id).toBe('title') // what an empty box shows as its hint
  })

  it('opens the layout of the slide shown in place of the slide, and Done goes back to that slide', async () => {
    const { link, session, state } = await editable()
    expect(await session.editLayout()).toBe('editing')
    expect(state.editing).toEqual({ layout: 'l1', from: 's1' })
    expect(state.activeSlide).toBe('l1')
    expect(session.underOf('l1')).toEqual([])
    expect(link.last('presence').regions).toEqual([{ kind: 'objects', holder: 'l1', ids: [] }]) // the others see me here (D1547)
    await session.editLayout('basic')
    expect(state.activeSlide).toBe('l1') // a built-in one is not opened
    await session.leaveLayout()
    expect(state.editing).toBeNull()
    expect(state.activeSlide).toBe('s1')
  })

  it('says a built-in layout is built in, and opens nothing', async () => {
    const { session, state } = await editable()
    await session.showSlide('s2')
    expect(await session.editLayout()).toBe('builtin')
    expect(state.editing).toBeNull()
    expect(state.activeSlide).toBe('s2')
  })

  it('counts the others who edit the same layout', async () => {
    const { link, session } = await editable()
    await session.editLayout()
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { regions: [{ kind: 'objects', holder: 'l1', ids: [] }], locked: false } })
    link.push('ephemeral', { kind: 'presence', sender: 'cy', data: { regions: [{ kind: 'objects', holder: 's1', ids: [] }], locked: false } })
    expect(session.othersOnLayout()).toBe(1)
    link.push('ephemeral', { kind: 'presence', sender: 'ben', data: { gone: true } })
    expect(session.othersOnLayout()).toBe(0)
  })

  it('adds a placeholder with a purpose of its own; a List is a text placeholder', async () => {
    const { link, session } = await editable()
    await session.editLayout()
    expect(await session.addPlaceholder('text', { x: 10, y: 20, w: 300, h: 100 })).toBe('p9')
    expect(link.last('add_placeholder')).toMatchObject({ layout: 'l1', kind: 'text', purpose: 'Text', x: 10, y: 20, w: 300, h: 100 })
    await session.addPlaceholder('list', { x: 0, y: 0, w: 300, h: 100 })
    expect(link.last('add_placeholder')).toMatchObject({ kind: 'text', purpose: 'List' })
    await session.addPlaceholder('picture', { x: 0, y: 0, w: 300, h: 100 })
    expect(link.last('add_placeholder')).toMatchObject({ kind: 'picture', purpose: 'Picture' })
  })

  it('makes a free text box a placeholder, renames one, refuses a taken purpose without asking, and frees one', async () => {
    const { link, session } = await editable()
    await session.editLayout()
    expect(await session.makePlaceholder('footer')).toBe(true)
    expect(link.last('mark_placeholder')).toMatchObject({ id: 'footer', purpose: 'Text' })
    expect(await session.setPurpose('footer', 'Footer')).toBe(true)
    expect(link.last('mark_placeholder')).toMatchObject({ id: 'footer', purpose: 'Footer' })
    const asked = link.count('mark_placeholder')
    expect(await session.setPurpose('footer', 'Title')).toBe(false)
    expect(link.count('mark_placeholder')).toBe(asked)
    expect(await session.unmarkPlaceholder('title')).toBe(true)
    expect(link.last('unmark_placeholder')).toMatchObject({ id: 'title' })
  })

  it('says what the layout is for, and follows the list of layouts', async () => {
    const { link, session, state } = await editable()
    await session.editLayout()
    await session.describeLayout('Two options side by side')
    expect(link.last('describe_layout')).toMatchObject({ layout: 'l1', purpose: 'Two options side by side' })
    link.handlers.layouts = () => [LAYOUTS[0], { ...LAYOUTS[1], purpose: 'Two options side by side' }]
    link.push('layouts', { type: 'layouts' })
    await vi.waitFor(() => expect(state.layouts[1]!.purpose).toBe('Two options side by side'))
  })

  it('stays on the layout when the slides are read again', async () => {
    const { link, session, state } = await editable()
    await session.editLayout()
    link.push('slides', { type: 'slides' })
    await vi.waitFor(() => expect(link.count('slides')).toBe(2))
    await vi.waitFor(() => expect(session.slideObjects('l1').map((o) => o.id)).toEqual(['footer', 'title']))
    expect(state.activeSlide).toBe('l1')
  })
})

describe('New layout… (E10.27)', () => {
  const LAYOUTS = [
    { id: 'basic', name: 'Basic', purpose: '', origin: 'builtin', hidden: false, slides: 1 },
    { id: 'l1', name: 'Two lists', purpose: '', origin: 'document', hidden: false, slides: 0 },
  ]
  async function deck() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    let layouts = [...LAYOUTS]
    link.handlers.slide = ({ slide }) => ({ revision: 'main:0', slide, layout: 'basic', under: [], objects: [text('t1')] })
    link.handlers.layouts = () => layouts
    link.handlers.layout = ({ layout }) => ({ revision: 'main:0', layout, ...layouts.find((l) => l.id === layout), objects: [] })
    link.handlers.new_layout = (p: any) => {
      layouts = [...layouts, { id: 'l2', name: p.name, purpose: p.purpose, origin: 'document', hidden: false, slides: 0 }]
      return { layout: 'l2', revision: 'main:1' }
    }
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('copies the layout of the slide shown and opens the copy; the slide still follows its own', async () => {
    const { link, session, state } = await deck()
    expect(await session.newLayout('My basic', 'Plain slides')).toBe(true)
    expect(link.last('new_layout')).toMatchObject({ copy_of: 'basic', name: 'My basic', purpose: 'Plain slides' })
    expect(state.editing).toEqual({ layout: 'l2', from: 's1' })
    expect(state.layoutOf.s1).toBe('basic')
  })

  it('copies the layout being edited, and refuses a name that is taken without asking', async () => {
    const { link, session } = await deck()
    await session.editLayout('l1')
    const asked = link.count('new_layout')
    expect(await session.newLayout('two LISTS', '')).toBe(false)
    expect(link.count('new_layout')).toBe(asked)
    await session.newLayout('Two lists with picture', '')
    expect(link.last('new_layout')).toMatchObject({ copy_of: 'l1' })
  })
})

describe('choosing a layout for a slide (E10.5)', () => {
  const LAYOUTS = [
    { id: 'basic', name: 'Basic', purpose: '', origin: 'builtin', hidden: false, slides: 1 },
    { id: 'l1', name: 'Two lists', purpose: '', origin: 'document', hidden: false, slides: 0 },
  ]
  async function deck() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    link.handlers.slide = ({ slide }) => ({ revision: 'main:0', slide, layout: 'basic', under: [], objects: [text('t1')] })
    link.handlers.layouts = () => LAYOUTS
    link.handlers.layout = ({ layout }) => ({ revision: 'main:0', layout, objects: [] })
    link.handlers.set_slide_layout = () => ({ revision: 'main:1' })
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state }
  }

  it('asks the server to put the slide shown on the layout chosen', async () => {
    const { link, session } = await deck()
    expect(await session.chooseLayout('l1')).toBe(true)
    expect(link.last('set_slide_layout')).toMatchObject({ slide: 's1', layout: 'l1' })
  })

  it('asks nothing for a layout the presentation does not have, nor while a layout is being edited', async () => {
    const { link, session } = await deck()
    expect(await session.chooseLayout('nope')).toBe(false)
    await session.editLayout('l1')
    expect(await session.chooseLayout('basic')).toBe(false)
    expect(link.count('set_slide_layout')).toBe(0)
  })
})

describe('the offer on a slide (E10.5)', () => {
  const LAYOUTS = [
    { id: 'basic', name: 'Basic', purpose: '', origin: 'builtin', hidden: false, slides: 0, to_name: false, parent: '' },
    { id: 'l1', name: 'Two lists', purpose: '', origin: 'document', hidden: false, slides: 2, to_name: false, parent: '' },
    { id: 'l2', name: 'Two lists 2', purpose: '', origin: 'document', hidden: false, slides: 1, to_name: true, parent: 'l1' },
  ]
  async function deck() {
    const link = new FakeServer('creates', { welcome: WELCOME })
    server(link, [text('t1')])
    let undone = 0
    link.handlers.slide = ({ slide }) => ({ revision: 'main:0', slide, layout: 'l2', under: [], objects: [text('t1')] })
    link.handlers.layouts = () => LAYOUTS
    link.handlers.layout = ({ layout }) => ({ revision: 'main:0', layout, objects: [] })
    link.handlers.update_layout_instead = () => ({ revision: 'main:1' })
    link.handlers.name_layout = () => ({ revision: 'main:1' })
    link.handlers.undo = () => {
      undone += 1
      if (undone === 2) link.push('slide_layout', { slide: 's1', layout: 'l1' }) // the second undo takes the deviation back
      return { revision: 'main:2', applied: true }
    }
    const session = new SlideSession(() => link, { retryDelays: [1] })
    await session.open()
    return { link, session, state: session.state, undone: () => undone }
  }

  it('is open on the slide shown while it follows a provisional layout, and closed while a layout is edited', async () => {
    const { session } = await deck()
    expect(session.offer()?.parent.name).toBe('Two lists')
    await session.editLayout('l1')
    expect(session.offer()).toBeNull()
  })

  it('updates the layout instead, and names the provisional layout, for the slide shown', async () => {
    const { link, session } = await deck()
    expect(await session.updateLayoutInstead()).toBe(true)
    expect(link.last('update_layout_instead')).toMatchObject({ slide: 's1' })
    expect(await session.nameLayout('Wide list', 'One wide list')).toBe(true)
    expect(link.last('name_layout')).toMatchObject({ layout: 'l2', name: 'Wide list', purpose: 'One wide list' })
    expect(await session.nameLayout('two LISTS', '')).toBe(false) // taken: refused without asking
  })

  it('asks the server what an update would do, for the slide shown', async () => {
    const { link, session } = await deck()
    link.handlers.update_layout_preview = () => ({ layout: 'Two lists', slides: [{ slide: 's1', here: true, changed: [], freed: [], removed: [] }] })
    expect((await session.updateLayoutPreview())?.layout).toBe('Two lists')
    expect(link.last('update_layout_preview')).toMatchObject({ slide: 's1' })
  })

  it('takes the offer back with as many undos as it takes the slide back to the layout it came from', async () => {
    const { session, undone } = await deck()
    expect(await session.takeOfferBack()).toBe(true)
    expect(undone()).toBe(2)
  })
})
