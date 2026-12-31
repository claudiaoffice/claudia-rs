import { describe, expect, it } from 'vitest'
import { reactive } from 'vue'
import type { CharId, TextParagraph } from '~/lib/protocol-4.generated'
import { emptyPeople, People, type PeopleState } from '~/lib/protocol-4/people'
import { ParagraphPlaces } from '~/lib/protocol-4/paragraph-places'
import { emptyTextView, LOOK_PAUSE_MS, TextView, type RenameListener, type TextViewState } from '~/lib/protocol-4/text-view'
import { NOTE_MS } from '~/lib/protocol-4/text-note'
import type { DeviceLinkState } from '~/lib/protocol-4/device-link'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import { HELLO, WELCOME, ScriptedSocket } from './scripted-device'
import { flush, ManualTime } from './manual-time'

const A = 'a000000000000001'
const B = 'b000000000000002'
const a = (n: number): CharId => [A, n]
const b = (n: number): CharId => [B, n]
const HI: TextParagraph[] = [{ id: a(1), style: 'body', chunks: [{ series: A, start: 2, text: 'Hi ', author: 'Ana', via: null }] }]
const WRITTEN = { version: 'v2', waiting: false }

type State = TextViewState & PeopleState & DeviceLinkState

/** A window open on a scripted device, its text view loaded with `text`, the caret at its end. */
async function opened(text: TextParagraph[] = HI, time = new ManualTime(), renames?: RenameListener) {
  const socket = new ScriptedSocket()
  const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
  const welcome = window.connect()
  socket.open()
  socket.answer(1, WELCOME)
  const state: State = reactive({ ...emptyTextView(), ...emptyPeople(), status: 'open', error: '', fileLost: null })
  const view = new TextView(state, { sleep: time.sleep, renames })
  const welcomed = await welcome
  new People(state).welcome(welcomed, window)
  view.welcome(welcomed, window)
  socket.answer(socket.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: text })
  await flush()
  return { socket, state, view }
}

function drawn(state: State): string[] {
  return state.paragraphs.map((p) => p.characters.map((c) => c.ch).join(''))
}

function sentEdits(socket: ScriptedSocket) {
  return socket.sent.filter((f) => f.method === 'replace_text')
}

describe('the text view of a composes window (Taiga #1055)', () => {
  it('loads the text after the welcome, with the caret at its end', async () => {
    const { state } = await opened()
    expect(drawn(state)).toEqual(['Hi '])
    expect(state.caretAt).toBe(4)
    expect(state.textReady).toBe(true)
  })

  it('[must not break: E18.3] draws typing at once, one request on its way, the next naming the id the answer gave', async () => {
    const { socket, state, view } = await opened()
    view.type('h')
    view.type('e')
    expect(drawn(state)).toEqual(['Hi he'])
    expect(sentEdits(socket).map((f) => f.params)).toEqual([{ after: a(4), text: 'h' }])
    const first = sentEdits(socket)[0]!
    socket.push('text', { cause: first.id, operations: [{ op: 'insert', after: a(4), chunk: { series: '~1', start: 1, text: 'h', author: 'Ana', via: null } }] })
    expect(drawn(state)).toEqual(['Hi he']) // its event waits for its answer: nothing doubled
    expect(sentEdits(socket)).toHaveLength(1) // and the edit stays on its way until its answer
    socket.answer(first.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    expect(drawn(state)).toEqual(['Hi he'])
    expect(sentEdits(socket)[1]?.params).toEqual({ after: ['~1', 1], text: 'e' })
  })

  it('[must not break: E18.2] keeps the paragraph Enter made the same one while the device answers and names it', async () => {
    const places = new ParagraphPlaces()
    const { socket, state, view } = await opened(HI, new ManualTime(), places)
    const keys = () => places.draw(state.paragraphs).map((p) => p.key)
    view.enter()
    const typed = keys()
    expect(typed).toHaveLength(2)
    const enter = sentEdits(socket)[0]!
    socket.push('text', { cause: enter.id, operations: [{ op: 'paragraph', after: a(4), paragraph: ['~1', 1], style: 'body' }] })
    socket.answer(enter.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    expect(state.paragraphs[1]?.id).toEqual(['~1', 1])
    expect(keys()).toEqual(typed)
    socket.push('named', { series: '~1', ids: [{ from: 1, to: a(5), count: 1 }] })
    expect(state.paragraphs[1]?.id).toEqual(a(5))
    expect(keys()).toEqual(typed)
  })

  it('renames the answer’s cursor by a named that came before the answer', async () => {
    const { socket, state, view } = await opened()
    view.type('h')
    view.type('e')
    const first = sentEdits(socket)[0]!
    socket.push('text', { cause: first.id, operations: [{ op: 'insert', after: a(4), chunk: { series: '~1', start: 1, text: 'h', author: 'Ana', via: null } }] })
    socket.push('named', { series: '~1', ids: [{ from: 1, to: a(5), count: 1 }] })
    socket.answer(first.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    expect(sentEdits(socket)[1]?.params).toEqual({ after: a(5), text: 'e' })
    expect(drawn(state)).toEqual(['Hi he'])
  })

  it('keeps the caret by its character when someone else types above it', async () => {
    const { socket, state } = await opened()
    socket.push('text', { operations: [{ op: 'insert', after: a(2), chunk: { series: B, start: 1, text: 'ey', author: 'Ben', via: null } }] })
    expect(drawn(state)).toEqual(['Heyi '])
    expect(state.caretAt).toBe(6)
  })

  it('moves the caret to the character before one someone else deleted', async () => {
    const { socket, state } = await opened()
    socket.push('text', { operations: [{ op: 'delete', char_ranges: [{ from: a(3), to: a(4) }] }] })
    expect(drawn(state)).toEqual(['H'])
    expect(state.caretAt).toBe(2)
  })

  it('takes Backspace off typing that has not gone yet', async () => {
    const { socket, state, view } = await opened()
    view.type('t')
    view.type('eh')
    view.backspace()
    view.backspace()
    expect(drawn(state)).toEqual(['Hi t'])
    socket.answer(sentEdits(socket)[0]!.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    expect(sentEdits(socket)).toHaveLength(1) // "eh" typed and taken off again never went
  })

  it('splits a paragraph at once on Enter, and puts the caret at the start of the new one', async () => {
    const { socket, state, view } = await opened()
    view.select(2, 2)
    view.enter()
    expect(drawn(state)).toEqual(['H', 'i '])
    expect(state.caretAt).toBe(3)
    expect(sentEdits(socket)[0]?.params).toEqual({ after: a(2), text: ' ' })
  })

  it('tells where the caret is after Enter at a paragraph’s start, which keeps it there (Q8)', async () => {
    const { socket, state, view } = await opened()
    view.select(1, 1)
    await flush()
    const looks = socket.sent.filter((f) => f.method === 'look').length
    view.enter()
    expect(drawn(state)).toEqual(['', 'Hi '])
    const edit = sentEdits(socket)[0]!
    expect(edit.params).toEqual({ after: null, text: ' ' })
    socket.push('text', { cause: edit.id, operations: [{ op: 'paragraph', after: null, paragraph: b(1), style: 'body' }] })
    socket.answer(edit.id, { ...WRITTEN, cursor: b(1) })
    await flush()
    expect(socket.sent.filter((f) => f.method === 'look')).toHaveLength(looks + 1)
    expect(socket.last('look')?.params).toEqual({ at: a(1) })
    expect(state.caretAt).toBe(2)
  })

  it('refuses before drawing where the words are held, and says by whom', async () => {
    const { socket, state, view } = await opened()
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [{ text: { from: a(2), to: a(4) } }], locked: true } })
    view.type('x')
    expect(drawn(state)).toEqual(['Hi '])
    expect(sentEdits(socket)).toHaveLength(0)
    expect(state.note).toEqual({ kind: 'held', user: 'Ben', own: false })
  })

  it('says who holds the words for a few seconds, and a newer note stays its own time', async () => {
    const time = new ManualTime()
    const { socket, state, view } = await opened(HI, time)
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [{ text: { from: a(2), to: a(4) } }], locked: true } })
    view.type('x')
    view.type('y')
    expect(time.asked).toEqual([NOTE_MS, NOTE_MS])
    time.asked = []
    await time.pass(NOTE_MS)
    expect(state.note).toBeNull()
    view.type('x')
    await flush()
    expect(state.note).toEqual({ kind: 'held', user: 'Ben', own: false })
  })

  it('keeps a note that is not about held words', async () => {
    const time = new ManualTime()
    const { socket, state, view } = await opened(HI, time)
    view.type('x')
    state.status = 'reconnecting'
    socket.drop(1006)
    await time.pass(NOTE_MS)
    expect(state.note).toEqual({ kind: 'dropped' })
    expect(time.asked).not.toContain(NOTE_MS)
  })

  it('takes an edit back after `locked`, with what was typed behind it there', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    view.type('y')
    socket.onmessage?.({ data: JSON.stringify({ id: sentEdits(socket)[0]!.id, ok: false, error: { code: 'locked', message: 'held', held_by: 'Ben', own_window: false } }) })
    await flush()
    expect(drawn(state)).toEqual(['Hi '])
    expect(state.caretAt).toBe(4)
    expect(state.note).toEqual({ kind: 'held', user: 'Ben', own: false })
    expect(sentEdits(socket)).toHaveLength(1)
  })

  it('loads the text again when the device does not know an id it was sent', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    socket.refuse(sentEdits(socket)[0]!.id, 'not_found', 'no such character')
    await flush()
    expect(state.textReady).toBe(false)
    expect(state.note).toEqual({ kind: 'reloaded' })
    socket.answer(socket.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: HI })
    await flush()
    expect(state.textReady).toBe(true)
    expect(drawn(state)).toEqual(['Hi '])
  })

  it('asks for the text again when a text event came while it was on its way', async () => {
    const socket = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
    const welcome = window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    const state: State = reactive({ ...emptyTextView(), ...emptyPeople(), status: 'open', error: '', fileLost: null })
    new TextView(state).welcome(await welcome, window)
    socket.push('text', { operations: [{ op: 'delete', char_ranges: [{ from: a(2), to: a(2) }] }] })
    socket.answer(socket.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: HI })
    await flush()
    expect(state.textReady).toBe(false)
    expect(socket.sent.filter((f) => f.method === 'paragraphs')).toHaveLength(2)
  })

  it('drops what was not answered when its socket goes, and refuses typing until it is back', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    state.status = 'reconnecting'
    socket.drop(1006)
    await flush()
    expect(drawn(state)).toEqual(['Hi '])
    expect(state.note).toEqual({ kind: 'dropped' })
    view.type('y')
    expect(drawn(state)).toEqual(['Hi '])
  })

  it('selects and types over the selection in one edit', async () => {
    const { socket, state, view } = await opened()
    view.select(state.markAt, state.caretAt - 1)
    view.select(state.markAt, state.caretAt - 1)
    expect(state.markAt).toBe(4)
    expect(state.caretAt).toBe(2)
    view.type('o')
    expect(drawn(state)).toEqual(['Ho'])
    expect(sentEdits(socket)[0]?.params).toEqual({ after: a(2), remove: { from: a(3), to: a(4) }, text: 'o' })
  })

  it('tells the device where the caret and the selection are after a pause, and only where they came to rest', async () => {
    const time = new ManualTime()
    const { socket, view } = await opened(HI, time)
    view.select(4, 2)
    view.select(4, 3) // on the way of a drag: the others are not told each step
    expect(socket.last('look')).toBeUndefined()
    await time.pass(LOOK_PAUSE_MS)
    expect(socket.sent.filter((f) => f.method === 'look').map((f) => f.params)).toEqual([{ at: a(3) }])
    socket.answer(socket.last('look')!.id, {})
    await flush()
    expect(socket.last('presence')?.params).toEqual({ regions: [{ text: { from: a(4), to: a(4) } }] })
    view.select(4, 4)
    await time.pass(LOOK_PAUSE_MS)
    socket.answer(socket.last('look')!.id, {})
    await flush()
    expect(socket.last('presence')?.params).toEqual({ regions: [] })
  })

  it('keeps its note when the browser reports the selection it already has', async () => {
    const { socket, state, view } = await opened()
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [{ text: { from: a(2), to: a(4) } }], locked: true } })
    view.type('x')
    expect(state.note).toEqual({ kind: 'held', user: 'Ben', own: false })
    view.select(4, 4)
    expect(state.note).toEqual({ kind: 'held', user: 'Ben', own: false })
    view.select(1, 1)
    expect(state.note).toBeNull()
  })

  it('deletes a word back and on, with the spaces between it and the caret', async () => {
    const { state, view } = await opened()
    view.type('there, you')
    view.backspace(true)
    expect(drawn(state)).toEqual(['Hi there, '])
    view.backspace(true)
    expect(drawn(state)).toEqual(['Hi there'])
    view.select(1, 1)
    view.deleteForward(true)
    expect(drawn(state)).toEqual([' there'])
    view.deleteForward(true)
    expect(drawn(state)).toEqual([''])
  })

  it('renames its own characters by a named that comes while nothing is on its way', async () => {
    const { socket, state, view } = await opened()
    view.type('h')
    const edit = sentEdits(socket)[0]!
    socket.push('text', { cause: edit.id, operations: [{ op: 'insert', after: a(4), chunk: { series: '~1', start: 1, text: 'h', author: 'Ana', via: null } }] })
    socket.answer(edit.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    socket.push('named', { series: '~1', ids: [{ from: 1, to: a(5), count: 1 }] })
    view.type('i')
    expect(sentEdits(socket)[1]?.params).toEqual({ after: a(5), text: 'i' })
    expect(drawn(state)).toEqual(['Hi hi'])
  })

  it('shrinks an edit not sent yet to what stays of what it removes, after someone else deletes', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    view.select(1, 1)
    view.select(state.markAt, state.caretAt + 1)
    view.select(state.markAt, state.caretAt + 1)
    view.deleteForward()
    socket.push('text', { operations: [{ op: 'delete', char_ranges: [{ from: a(2), to: a(2) }] }] })
    const first = sentEdits(socket)[0]!
    socket.push('text', { cause: first.id, operations: [{ op: 'insert', after: a(4), chunk: { series: '~1', start: 1, text: 'x', author: 'Ana', via: null } }] })
    socket.answer(first.id, { ...WRITTEN, cursor: ['~1', 1] })
    await flush()
    expect(sentEdits(socket)[1]?.params).toEqual({ after: a(1), remove: { from: a(3), to: a(3) }, text: '' })
    expect(drawn(state)).toEqual([' x'])
  })

  it('loads the text again when an answer does not match what the edit typed', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    socket.answer(sentEdits(socket)[0]!.id, { ...WRITTEN, cursor: a(4) })
    await flush()
    expect(state.note).toEqual({ kind: 'reloaded' })
    expect(socket.sent.filter((f) => f.method === 'paragraphs')).toHaveLength(2)
  })

  it('gives up loading the text again after a few times in a row, and says so', async () => {
    const { socket, state, view } = await opened()
    for (let i = 0; i < 4; i++) {
      socket.push('text', { operations: [{ op: 'insert', after: [B, 99], chunk: { series: B, start: 100, text: 'x', author: 'Ben', via: null } }] })
      await flush()
      const load = socket.last('paragraphs')!
      socket.answer(load.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: HI })
      await flush()
    }
    expect(state.note).toEqual({ kind: 'stuck' })
    expect(socket.sent.filter((f) => f.method === 'paragraphs')).toHaveLength(4)
    view.type('x')
    expect(sentEdits(socket)).toHaveLength(0)
  })

  it('says it is the person’s own other window when a `locked` refusal says so (D3177)', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    const id = sentEdits(socket)[0]!.id
    socket.onmessage?.({ data: JSON.stringify({ id, ok: false, error: { code: 'locked', message: 'held', held_by: 'Ana', own_window: true } }) })
    await flush()
    expect(state.note).toEqual({ kind: 'held', user: 'Ana', own: true })
  })

  it('takes back what was typed while new keys are still to come, says so, and types again once they are here (D3276)', async () => {
    const { socket, state, view } = await opened()
    const text = JSON.stringify(state.paragraphs)
    view.type('x')
    view.type('z') // waits behind the first, and goes with it
    socket.refuse(sentEdits(socket)[0]!.id, 'waits_for_keys', 'waits')
    await flush()
    expect(state.note).toEqual({ kind: 'waits_for_keys' })
    expect(sentEdits(socket)).toHaveLength(1)
    expect(JSON.stringify(state.paragraphs)).toBe(text)
    expect(socket.sent.filter((f) => f.method === 'paragraphs')).toHaveLength(1) // not loaded again
    view.type('y')
    expect(state.note).toBeNull()
    expect(sentEdits(socket)).toHaveLength(2)
  })

  it('takes a `locked` refusal that names no one for someone not known here, not the own other window (D3177)', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    socket.refuse(sentEdits(socket)[0]!.id, 'locked', 'held')
    await flush()
    expect(state.note).toEqual({ kind: 'held', user: null, own: false })
  })

  it('cuts a long paste into requests the device takes, and stops a paste at a held place', async () => {
    const { socket, state, view } = await opened()
    view.type('x'.repeat(32767 + 5))
    expect(sentEdits(socket)[0]?.params).toMatchObject({ after: a(4) })
    expect((sentEdits(socket)[0]?.params as { text: string }).text).toHaveLength(32767)
    socket.push('ephemeral', { sender: 'Ben', kind: 'presence', data: { regions: [{ text: { from: a(2), to: a(3) } }], locked: true } })
    view.select(2, 2)
    view.type('a\nb')
    expect(drawn(state)[1]).toBeUndefined()
  })

  it('says the text could not be loaded when the device refuses it on an open socket', async () => {
    const socket = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
    const welcome = window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    const state: State = reactive({ ...emptyTextView(), ...emptyPeople(), status: 'open', error: '', fileLost: null })
    new TextView(state).welcome(await welcome, window)
    socket.refuse(socket.last('paragraphs')!.id, 'restarted', 'the document closed')
    await flush()
    expect(state.note).toEqual({ kind: 'stuck' })
  })

  it('keeps typing queued elsewhere when `locked` refuses an edit whose removal someone else partly deleted', async () => {
    const hello: TextParagraph[] = [{ id: a(1), style: 'body', chunks: [{ series: A, start: 2, text: 'Hello world', author: 'Ana', via: null }] }]
    const { socket, state, view } = await opened(hello)
    view.select(7, 7)
    view.select(state.markAt, 12)
    view.type('X')
    const x = sentEdits(socket)[0]!
    expect(x.params).toEqual({ after: a(7), remove: { from: a(8), to: a(12) }, text: 'X' })
    view.select(3, 3)
    view.type('Z')
    socket.push('text', { operations: [{ op: 'delete', char_ranges: [{ from: a(8), to: a(8) }] }] })
    socket.refuse(x.id, 'locked', 'held')
    await flush()
    expect(drawn(state)).toEqual(['HeZllo orld'])
    expect(sentEdits(socket)[1]?.params).toEqual({ after: a(3), text: 'Z' })
  })

  it('does not take a text that may be older than an event it dropped, after asking three times', async () => {
    const socket = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => socket })
    const welcome = window.connect()
    socket.open()
    socket.answer(1, WELCOME)
    const state: State = reactive({ ...emptyTextView(), ...emptyPeople(), status: 'open', error: '', fileLost: null })
    new TextView(state).welcome(await welcome, window)
    for (let i = 0; i < 3; i++) {
      socket.push('text', { operations: [{ op: 'delete', char_ranges: [{ from: a(2), to: a(2) }] }] })
      socket.answer(socket.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: HI })
      await flush()
    }
    expect(state.textReady).toBe(false)
    expect(state.note).toEqual({ kind: 'reloaded' })
  })

  it('keeps typing not sent yet across a lost socket, and says what was dropped', async () => {
    const { socket, state, view } = await opened()
    view.type('x')
    view.select(2, 2)
    view.type('y')
    state.status = 'reconnecting'
    socket.drop(1006)
    await flush()
    expect(state.note).toEqual({ kind: 'dropped' })
    const again = new ScriptedSocket()
    const window = new WindowSocket({ url: 'ws://device/api/docs/d/ws', hello: HELLO, socket: () => again })
    const welcome = window.connect()
    again.open()
    again.answer(1, WELCOME)
    view.welcome(await welcome, window)
    state.status = 'open'
    again.answer(again.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs: HI })
    await flush()
    expect(drawn(state)).toEqual(['Hyi '])
    expect(again.last('replace_text')?.params).toEqual({ after: a(2), text: 'y' })
    expect(state.caretAt).toBe(3)
  })
})

describe('waiting until what was typed is sent (Taiga #1235)', () => {
  /** What `allSent` said, once it has said something. */
  function asked(view: TextView) {
    const said: { sent?: boolean } = {}
    void view.allSent().then((sent) => (said.sent = sent))
    return said
  }

  it('is done at once when nothing waits', async () => {
    const { view } = await opened()
    expect(await view.allSent()).toBe(true)
  })

  it('[must not break: E18.10] waits for every edit in the queue, not only for the one on its way', async () => {
    const { socket, view } = await opened()
    view.type('h')
    view.type('e')
    view.enter()
    const said = asked(view)
    for (const k of [0, 1, 2]) {
      await flush()
      expect([sentEdits(socket).length, said.sent]).toEqual([k + 1, undefined])
      const { id, params } = sentEdits(socket)[k]!
      const text = (params as { text: string }).text
      socket.push('text', { cause: id, operations: [{ op: 'insert', after: k ? ['~1', k] : a(4), chunk: { series: '~1', start: k + 1, text, author: 'Ana', via: null } }] })
      socket.answer(id, { ...WRITTEN, cursor: ['~1', k + 1] })
    }
    await flush()
    expect(said.sent).toBe(true)
  })

  it('says no as soon as the device is lost, with words on their way or still waiting', async () => {
    const { socket, state, view } = await opened()
    view.type('h')
    view.type('e')
    const said = asked(view)
    state.status = 'reconnecting'
    socket.drop(1006)
    await flush()
    expect(said.sent).toBe(false)
    expect(await view.allSent()).toBe(false)
  })

  it('waits while the text is loaded again, and says no when it can\'t be', async () => {
    const { socket, view } = await opened()
    view.type('h')
    socket.refuse(sentEdits(socket)[0]!.id, 'not_found', 'no such character')
    await flush()
    const said = asked(view)
    await flush()
    expect(said.sent).toBeUndefined()
    socket.refuse(socket.last('paragraphs')!.id, 'internal', 'no')
    await flush()
    expect(said.sent).toBe(false)
  })
})
