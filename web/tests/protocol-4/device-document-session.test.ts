// What the windows of all three apps share on a claudia device (D3305), seen in a window that has nothing of its own yet, as
// those of creates and computes begin: the document, who is here, the history, and a notice for what is not built.
import { reactive } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import { sayingNotBuilt } from '~/lib/menus/window-handlers'
import type { Welcome } from '~/lib/protocol-4.generated'
import { DeviceDocumentSession, emptyDocumentWindow, type WindowFeature } from '~/lib/protocol-4/device-document-session'
import { documentFields } from '~/lib/protocol-4/document-window-state'
import { WindowSocket } from '~/lib/protocol-4/window-socket'
import type { BaseState } from '~/lib/window-state'
import { ManualTime, flush } from './manual-time'
import { WELCOME, ScriptedSocket } from './scripted-device'

const BEN = { id: 7, user: 'Ben', color: '#3cb44b' }

/** The session of a window that shows nothing of its document yet. */
class PlainSession extends DeviceDocumentSession {
  protected override allSent = () => Promise.resolve(true)
  protected override shownText = () => ''
  protected override dropUnsent = () => {}
}

/** A window of creates on a device, welcomed, with `features` as its app's modules. */
async function plainWindow(welcome: Partial<Welcome> = {}, features: WindowFeature[] = []) {
  const sockets: ScriptedSocket[] = []
  const time = new ManualTime()
  const makeSocket = () =>
    new WindowSocket({
      url: 'ws://device',
      hello: { protocol: 4, user: 'Ana', password: '' },
      socket: () => {
        const socket = new ScriptedSocket()
        sockets.push(socket)
        return socket
      },
    })
  const device = reactive(emptyDocumentWindow('creates'))
  const state = reactive(documentFields(device, '')) as BaseState
  const session = new PlainSession({ device, state, features, actions: [] }, makeSocket, { sleep: time.sleep })
  const opening = session.open()
  sockets[0]!.open()
  sockets[0]!.answer(1, { ...WELCOME, ...welcome })
  await opening
  return { session, state, sockets, time }
}

describe('a document window without anything of its app', () => {
  it('[must not break: E18.15] shows the document, who is here and the history', async () => {
    const { state, sockets } = await plainWindow({ people: [BEN] })
    expect(state).toMatchObject({ app: 'creates', doc: WELCOME.doc, name: 'Letter', status: 'open', me: { user: 'Ana', role: 'owner' }, people: [{ user: 'Ben' }], bar: '' })
    const line = { step: 'a-1', author: 'Ana', origin: 'do' as const, time: '2026-12-30T14:03:12Z', description: { kind: 'created' as const } }
    sockets[0]!.answer(sockets[0]!.last('log')!.id, [{ ...line, of: null, redacted: false }])
    await flush()
    expect(state.entries.map((entry) => [entry.revision, entry.author])).toEqual([['a-1', 'Ana']])
  })

  it('[must not break: E18.15] asks the device for no text', async () => {
    const { sockets } = await plainWindow()
    expect(sockets[0]!.last('paragraphs')).toBeUndefined()
  })

  it('[must not break: E18.15] shares the document, and says of a new slide that it is not built, without doing it', async () => {
    const { session, state } = await plainWindow()
    const share = { run: vi.fn() }
    const newSlide = { run: vi.fn() }
    const handlers = sayingNotBuilt({ 'file.manage.share': share, 'edit.new-slide': newSlide }, session)
    handlers['file.manage.share']!.run()
    expect(share.run).toHaveBeenCalledOnce()
    expect(state.notice).toBeNull()
    handlers['edit.new-slide']!.run()
    expect(newSlide.run).not.toHaveBeenCalled()
    expect(state.notice?.text).toBe('This is not in this build yet.')
  })

  it('does not do what needs a text, such as copying words and saving them for other programs', async () => {
    const { session } = await plainWindow()
    for (const action of ['edit.copy', 'edit.paste', 'view.page', 'file.manage.export']) expect(session.builtActions.has(action), action).toBe(false)
  })

  it('does the menu actions of each module it is given', async () => {
    const slides: WindowFeature = { actions: ['edit.new-slide'], welcome: vi.fn() }
    const { session, sockets } = await plainWindow({}, [slides])
    expect(session.builtActions.has('edit.new-slide')).toBe(true)
    expect(slides.welcome).toHaveBeenCalledOnce()
    expect(sockets).toHaveLength(1)
  })

  it('offers no Undo while there is nothing to undo', async () => {
    const { state } = await plainWindow()
    expect([state.canUndo, state.canRedo]).toEqual([false, false])
  })

  it('says that a file for another program is not built, where the device makes none of such a document', async () => {
    const { session, sockets } = await plainWindow()
    await session.flush()
    const made = session.officeFiles.make('docx')
    await flush()
    sockets[0]!.refuse(sockets[0]!.last('export_office')!.id, 'not_in_this_build', 'not yet')
    expect(await made).toEqual({ refused: 'not_built' })
  })

  it('says that the device is lost, and connects again', async () => {
    const { state, sockets, time } = await plainWindow()
    sockets[0]!.drop(1006)
    expect(state.status).toBe('reconnecting')
    expect(state.bar).not.toBe('')
    await time.pass(250)
    sockets[1]!.open()
    sockets[1]!.answer(1, WELCOME)
    await flush()
    expect(state).toMatchObject({ status: 'open', bar: '' })
  })
})
