// While her print preview is open, nothing she does changes the document (UX-103, D1762): the session's one request
// path refuses every change before anything is sent and says why, whatever asked for it (a key, a paste, a gesture, the
// history). What belongs to printing still goes out: the page setup and the language (a step for everybody, D917),
// the record that she printed (D1271), and the chat.
import { describe, expect, it } from 'vitest'
import { Session } from '~/lib/session'
import { DEFAULT_PAGE } from '~/lib/print/setup'
import { FakeServer } from './support/fake-server'

const PREVIEW = 'Not while the print preview is open.'

async function opened() {
  const link = new FakeServer('computes')
    .on('set_cells', { revision: 'main:2' })
    .on('undo', { applied: true })
    .on('set_print_page', { revision: 'main:2' })
    .on('set_language', { revision: 'main:2' })
    .on('report_output', { recorded: true })
    .on('chat', {})
  const session = new Session(() => link, { retryDelays: [0], storage: { getItem: () => null, setItem: () => {} } })
  await session.open()
  link.calls = []
  return { link, session }
}

const sent = (link: FakeServer) => link.calls.map((call) => call.method)

describe('a session whose print preview is open', () => {
  it('[must not break: UX-103] refuses a change before it is sent, and says why', async () => {
    // The key risk of UX-103: a key, a paste or a gesture changes the document from behind the preview.
    const { link, session } = await opened()
    session.openPrintPreview()
    expect(await session.setCells('s1', [{ row: 0, col: 0, input: '2' }])).toBe(false)
    expect(sent(link)).toEqual([])
    expect(session.state.notice).toMatchObject({ kind: 'warning', text: PREVIEW })
  })

  it('refuses to move through the history', async () => {
    const { link, session } = await opened()
    session.openPrintPreview()
    expect(await session.undo()).toBe(false)
    expect(sent(link)).toEqual([])
  })

  it('refuses taking back a proposal to restore: the server calls it a move through the history (D2026)', async () => {
    // the hand-kept list of history moves had left it out, so it went out from behind the preview
    const { link, session } = await opened()
    session.openPrintPreview()
    expect(await session.withdrawRestore()).toBe(false)
    expect(sent(link)).toEqual([])
  })

  it('still sends what belongs to printing: the page setup, the language and the record of a print', async () => {
    const { link, session } = await opened()
    session.openPrintPreview()
    await session.setPrintPage(DEFAULT_PAGE)
    await session.setLanguage('de')
    await session.reportOutput('print', 2)
    expect(sent(link).filter((method) => method !== 'audit_log')).toEqual(['set_print_page', 'set_language', 'report_output'])
  })

  it('still sends a chat message', async () => {
    const { link, session } = await opened()
    session.openPrintPreview()
    await session.say('Looks good')
    expect(sent(link)).toEqual(['chat'])
  })

  it('sends changes again once the preview is closed', async () => {
    const { link, session } = await opened()
    session.openPrintPreview()
    session.closePrintPreview()
    expect(await session.setCells('s1', [{ row: 0, col: 0, input: '2' }])).toBe(true)
    expect(sent(link)).toEqual(['set_cells'])
  })
})
