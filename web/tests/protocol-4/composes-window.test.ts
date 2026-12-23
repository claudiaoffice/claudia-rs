// What the real composes window is given of its device session (E18.2): the text in the editor's places, one caret, what
// others do, and for everything not built yet a notice, but never one nobody asked for.
import { describe, expect, it } from 'vitest'
import type { CharId } from '~/lib/protocol-4.generated'
import type { ComposesWindowSession } from '~/lib/window-session'
import { openOnDevice } from '~/lib/protocol-4/opening'
import { NOT_BUILT_COMMANDS, SILENT_READS } from '~/lib/protocol-4/not-built'
import { WELCOME, ScriptedSocket } from './scripted-device'
import { flush, ManualTime } from './manual-time'

const NOT_BUILT = 'This is not in this build yet.'
const a = (n: number): CharId => ['a000000000000001', n]
const chunk = (start: number, text: string) => ({ series: 'a000000000000001', start, text, author: 'Ana', via: null })
const TEXT = [
  { id: a(1), style: 'body', chunks: [chunk(2, 'One')] },
  { id: a(5), style: 'body', chunks: [chunk(6, 'Two')] },
]

async function opened(paragraphs = TEXT) {
  const time = new ManualTime()
  const socket = new ScriptedSocket()
  const opening = openOnDevice({ doc: 'd', url: () => 'ws://device', user: 'Ana', password: '', locale: 'en', socket: () => socket }, { sleep: time.sleep })
  socket.open()
  socket.answer(1, WELCOME)
  const session = await opening
  const window: ComposesWindowSession = session
  socket.answer(socket.last('paragraphs')!.id, { version: 'v1', styles: {}, lists: [], schemes: [], paragraphs })
  await flush()
  return { window, session, socket, time, state: window.state }
}
const texts = (window: ComposesWindowSession) => window.state.paragraphs.map((p) => p.text)

describe('the composes window on a device', () => {
  it('[must not break: E18.2] shows a line for each step, with who, when and what they did', async () => {
    const { socket, state, session } = await opened()
    const line = { origin: 'do' as const, time: '2026-12-23T14:03:12Z' }
    const typed = (text: string) => ({ kind: 'typed' as const, words: { text, cut: false } })
    socket.answer(socket.last('log')!.id, [{ ...line, step: 'a-1', author: null, description: typed('One'), of: null, redacted: false }])
    await flush()
    socket.push('command', { ...line, step: 'a-2', version: 'v2', author: 'Ana', description: typed('Two') })
    expect(state.entries).toEqual([
      { ...line, revision: 'a-1', author: 'Someone on another device', label: 'typed “One”', summary: 'typed “One”' },
      { ...line, revision: 'a-2', author: 'Ana', label: 'typed “Two”', summary: 'typed “Two”' },
    ])
    expect(session.device.version).toBe('v2')
  })

  it('[must not break: E18.2] shows the document by its name, its text, and the caret at the end', async () => {
    const { window, state } = await opened()
    expect(state).toMatchObject({ app: 'composes', doc: WELCOME.doc, name: 'Letter', status: 'open', textReady: true, me: { user: 'Ana', role: 'owner' } })
    expect(texts(window)).toEqual(['One', 'Two'])
    const end = { paragraph: state.paragraphs[1]!.id, offset: 3 }
    expect(state.selection).toEqual({ anchor: end, focus: end })
    expect(Object.values(state.styles).map((s) => s.name)).toEqual(['Body text'])
    expect(state.paragraphs.every((p) => p.style === window.currentStyle())).toBe(true)
  })

  it('[must not break: E18.2] types where she put the caret, and reads the caret back at once', async () => {
    const { window, state } = await opened()
    const first = state.paragraphs[0]!.id
    window.setSelection({ paragraph: first, offset: 1 })
    expect(state.selection?.focus).toEqual({ paragraph: first, offset: 1 })
    window.type('x')
    expect(texts(window)).toEqual(['Oxne', 'Two'])
    expect(state.selection?.focus).toEqual({ paragraph: first, offset: 2 })
    void window.newline()
    expect(texts(window)).toEqual(['Ox', 'ne', 'Two'])
    expect(state.selection?.focus).toEqual({ paragraph: state.paragraphs[1]!.id, offset: 0 })
    window.deleteBackward()
    expect(texts(window)).toEqual(['Oxne', 'Two'])
    window.deleteForward(true)
    expect(texts(window)).toEqual(['Ox', 'Two'])
  })

  it('copies, cuts and replaces what is selected, across paragraphs', async () => {
    const { window, state } = await opened()
    const [one, two] = state.paragraphs.map((p) => p.id)
    window.setSelection({ paragraph: two!, offset: 1 }, { paragraph: one!, offset: 1 })
    expect(window.isCollapsed()).toBe(false)
    expect(window.range()).toEqual([{ paragraph: one, offset: 1 }, { paragraph: two, offset: 1 }])
    expect(window.selectedText()).toBe('ne\nT')
    expect(window.cut()).toBe('ne\nT')
    expect(texts(window)).toEqual(['Owo'])
    expect(window.cut()).toBe('')
    expect(texts(window)).toEqual(['Owo'])
    window.setSelection({ paragraph: one!, offset: 0 }, { paragraph: one!, offset: 1 })
    void window.replaceSelection('')
    expect(texts(window)).toEqual(['wo'])
    window.paste('T\nx')
    expect(texts(window)).toEqual(['T', 'xwo'])
  })

  it('leaves out the sign that stands for an object when it is pasted', async () => {
    const { window } = await opened()
    window.paste('a\uFFFCb')
    expect(texts(window)).toEqual(['One', 'Twoab'])
  })

  it('[must not break: E18.2] says that a style is not in this build yet, and leaves the text as it is', async () => {
    const { window, state, socket } = await opened()
    const before = JSON.stringify(state.paragraphs)
    expect(await window.setStyle('heading1')).toBe(false)
    expect(state.notice?.text).toBe(NOT_BUILT)
    expect(JSON.stringify(state.paragraphs)).toBe(before)
    expect(socket.last('replace_text')).toBeUndefined()
  })

  it('says so for every command that is not built, and again each time it is asked for', async () => {
    const { window, state } = await opened()
    for (const name of Object.keys(NOT_BUILT_COMMANDS) as (keyof typeof NOT_BUILT_COMMANDS)[]) {
      const last = state.notice?.id
      await (window[name] as () => unknown)()
      expect(state.notice?.text, name).toBe(NOT_BUILT)
      expect(state.notice?.id, name).not.toBe(last)
    }
  })

  it('[must not break: E18.2] shows no notice for what the window reads by itself', async () => {
    const { window, state } = await opened()
    for (const name of Object.keys(SILENT_READS) as (keyof typeof SILENT_READS)[]) await (window[name] as () => unknown)()
    window.tab(false)
    window.clearBack()
    window.setAnchorProvider(null)
    await window.selectObject(null)
    await window.flush()
    expect(state.notice).toBeNull()
  })

  it('leaves the text as it is for someone who may only look, and tells her', async () => {
    const { window, session, state, socket } = await opened()
    session.device.me = { ...session.device.me!, role: 'viewer' }
    const edits = [() => window.type('x'), () => window.newline(), () => window.paste('x'), () => window.replaceSelection('x'), () => window.cut(), () => window.deleteBackward(), () => window.deleteForward()]
    for (const edit of edits) {
      state.notice = null
      void edit()
      expect(state.notice).toMatchObject({ text: 'You can only look at this document.' })
    }
    expect(texts(window)).toEqual(['One', 'Two'])
    expect(socket.last('replace_text')).toBeUndefined()
  })

  it('does not claim that no guide was found', async () => {
    const { window, state } = await opened()
    expect(await window.helpSearch('print')).toBe(false)
    expect(state.notice).toBeNull()
  })

  it('leaves Tab to the browser, and a pasted fence to be pasted as text', async () => {
    const { window, state } = await opened()
    expect(window.tab(false)).toBe(false)
    expect(await window.pasteFence('```latex\nx\n```', state.selection!.focus)).toBeNull()
  })

  it('shows who else is here once each, and what they do in the text', async () => {
    const { state, socket } = await opened()
    socket.push('joined', { id: 7, user: 'Ben', color: '#3cb44b' })
    socket.push('joined', { id: 8, user: 'Ben', color: '#3cb44b' })
    socket.push('joined', { id: 9, user: 'Ana', color: '#e6194b' }) // her own other window
    socket.push('joined', { id: 10, user: '', color: '#ffe119' })
    expect(state.people.map((p) => p.user)).toEqual(['Ben', 'Someone without a name'])
    socket.push('held', { items: [{ user: 'Ben', own_window: false, after: a(1), char_range: { from: a(2), to: a(3) } }] })
    expect(state.others?.words).toEqual([{ kind: 'held', paragraph: state.paragraphs[0]!.id, start: 0, end: 2, color: '#3cb44b', says: 'Held by Ben' }])
  })

  it('says how it stands with the other devices, and why typing was refused', async () => {
    const { window, state, socket } = await opened()
    expect(state.bar).toBe('')
    expect(state.linkWords).toBe('Connected to your device')
    socket.push('connected', { connected: false, apart: true })
    expect(state.bar).toMatch(/^Not connected to other devices/)
    socket.push('held', { items: [{ user: 'Ben', own_window: false, after: a(5), char_range: { from: a(6), to: a(8) } }] })
    window.type('x')
    expect(state.textNotes?.text).toBe('Ben is typing here')
    expect(state.notice).toBeNull()
  })
})
