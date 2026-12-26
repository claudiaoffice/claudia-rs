// The file of an open document is deleted or replaced (Taiga #1213, D3230): what the window says, that nothing more is
// typed, that the text can be copied, and when the new file can be opened.
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import LostFileScreen from '~/components/document/LostFileScreen.vue'
import { lostFileWords, newFileOpens } from '~/lib/lost-file'
import { openOnDevice } from '~/lib/protocol-4/opening'
import { ScriptedSocket, WELCOME } from './protocol-4/scripted-device'
import { ManualTime, flush } from './protocol-4/manual-time'

const chunk = (start: number, text: string) => ({ series: 'a000000000000001', start, text, author: 'Ana', via: null })
const text = (...words: string[]) => ({
  version: 'v1',
  styles: {},
  lists: [],
  schemes: [],
  paragraphs: words.map((word, k) => ({ id: ['a000000000000001', 10 * k + 1], style: 'body', chunks: [chunk(10 * k + 2, word)] })),
})

/** A window open on "Letter", which reads `words`. */
async function opened(...words: string[]) {
  const sockets: ScriptedSocket[] = []
  const time = new ManualTime()
  const socket = () => {
    sockets.push(new ScriptedSocket())
    return sockets.at(-1)!
  }
  const opening = openOnDevice({ doc: 'd', url: () => 'ws://device', user: 'Ana', password: '', socket }, { sleep: time.sleep })
  sockets[0]!.open()
  sockets[0]!.answer(1, WELCOME)
  const session = await opening
  /** The device answers the window's request for the text. */
  const reads = async (...said: string[]) => {
    sockets.at(-1)!.answer(sockets.at(-1)!.last('paragraphs')!.id, text(...said))
    await flush()
  }
  await reads(...words)
  return { session, sockets, time, reads }
}
const texts = (session: { state: { paragraphs: { text: string }[] } }) => session.state.paragraphs.map((p) => p.text)

describe('the file of an open document', () => {
  it('[must not break: E18.13] is deleted: the window says so, connects no more and takes no more typing', async () => {
    const { session, sockets, time } = await opened('One', 'Two')
    sockets[0]!.drop(4404)
    await time.pass(60_000)
    expect(session.state).toMatchObject({ status: 'closed', fileLost: 'gone' })
    expect(sockets).toHaveLength(1)
    session.type('x')
    expect(texts(session)).toEqual(['One', 'Two'])
  })

  it('[must not break: E18.13] is replaced: the window says so before it shows anything of the new file', async () => {
    const { session, sockets, time } = await opened('One')
    sockets[0]!.drop(4514)
    await time.pass(60_000)
    expect(session.state).toMatchObject({ status: 'closed', fileLost: 'replaced' })
    expect(sockets).toHaveLength(1)
    session.type('x')
    expect(texts(session)).toEqual(['One'])
  })

  it('is found deleted only as the window connects again, by a refusal or a close', async () => {
    for (const told of ['refused', 'closed'] as const) {
      const { session, sockets, time } = await opened('One')
      sockets[0]!.drop(4512)
      await time.pass(250)
      if (told === 'refused') {
        sockets[1]!.open()
        sockets[1]!.refuse(1, 'not_found', 'no document by that id is here')
      } else {
        sockets[1]!.drop(4404)
      }
      await flush()
      expect(session.state).toMatchObject({ status: 'closed', fileLost: 'gone' })
    }
  })

  it('is not lost when the window ends for another reason, or is closed by the person', async () => {
    const held = await opened('One')
    held.sockets[0]!.drop(4513)
    expect(held.session.state).toMatchObject({ status: 'closed', fileLost: null })
    const closed = await opened('One')
    closed.session.close()
    expect(closed.session.state).toMatchObject({ status: 'closed', fileLost: null })
  })

  it('[must not break: E18.13] gives all of its text to copy, a line for each paragraph, with what was typed last', async () => {
    for (const code of [4404, 4514]) {
      const { session, sockets } = await opened('One', 'Two')
      session.type('!')
      session.type('?')
      sockets[0]!.drop(code) // before the device answered either key
      await flush()
      expect(session.lostFile.text()).toBe('One\nTwo!?')
    }
  })

  it('gives what was typed last also when the window first tried to come back', async () => {
    const { session, sockets, time } = await opened('One')
    session.type('!')
    sockets[0]!.drop(4512)
    await time.pass(250)
    sockets[1]!.open()
    sockets[1]!.refuse(1, 'not_found', 'no document by that id is here')
    await flush()
    expect(session.state.fileLost).toBe('gone')
    expect(session.lostFile.text()).toBe('One!')
  })

  it('[must not break: E18.13] writes nothing into the new file that was typed into the old one', async () => {
    const { session, sockets, time, reads } = await opened('One', 'Two')
    session.type('!')
    session.setSelection({ paragraph: session.state.paragraphs[0]!.id, offset: 0 })
    session.type('x') // waits until the first is answered
    sockets[0]!.drop(4514)
    await flush()
    session.lostFile.openNew()
    await time.pass(250)
    sockets[1]!.open()
    sockets[1]!.answer(1, WELCOME)
    await flush()
    await reads('One', 'Two')
    expect(sockets[1]!.last('replace_text')).toBeUndefined()
    expect(session.lostFile.text()).toBe('One\nTwo')
  })

  it('opens the new file in the same window when the person asks for it, waiting until it settled', async () => {
    const { session, sockets, time, reads } = await opened('One')
    sockets[0]!.drop(4514)
    session.lostFile.openNew()
    expect(session.state).toMatchObject({ status: 'reconnecting', fileLost: null })
    await time.pass(250)
    sockets[1]!.open()
    sockets[1]!.refuse(1, 'restarted', 'the file is still changing')
    await flush()
    await time.pass(500)
    sockets[2]!.open()
    sockets[2]!.answer(1, WELCOME)
    await flush()
    await reads('Yesterday')
    expect(session.state).toMatchObject({ status: 'open', fileLost: null })
    expect(texts(session)).toEqual(['Yesterday'])
  })

  it('opens nothing new while the window is open, or once its file is gone', async () => {
    const { session, sockets, time } = await opened('One')
    session.lostFile.openNew()
    expect(session.state.status).toBe('open')
    sockets[0]!.drop(4404)
    session.lostFile.openNew()
    await time.pass(60_000)
    expect(session.state).toMatchObject({ status: 'closed', fileLost: 'gone' })
    expect(sockets).toHaveLength(1)
  })
})

describe('whether the new file opens as the same document', () => {
  const says = (status: number, said?: unknown) => vi.fn<typeof fetch>(async () => new Response(JSON.stringify(said ?? null), { status }))

  it('is so when claudia works on a file of the document', async () => {
    const fetchImpl = says(200, { files: [{ name: 'Thesis.claudia', modified: 1, in_use: true }] })
    expect(await newFileOpens('http://d', 'a-1', fetchImpl)).toBe(true)
    expect(fetchImpl.mock.calls[0]?.[0]).toBe('http://d/api/docs/a-1/files')
  })

  it("is not when the file is another document's, when the person would have to choose, or when the device does not say", async () => {
    const files = (...in_use: boolean[]) => ({ files: in_use.map((used) => ({ name: 'x', modified: 1, in_use: used })) })
    for (const fetchImpl of [says(200, files()), says(200, files(false, false)), says(500), says(200, null), says(200, { files: 'x' })]) {
      expect(await newFileOpens('http://d', 'a-1', fetchImpl)).toBe(false)
    }
    const offline = vi.fn<typeof fetch>(() => Promise.reject(new TypeError('offline')))
    expect(await newFileOpens('http://d', 'a-1', offline)).toBe(false)
  })
})

describe('the screen', () => {
  const shown = (why: 'gone' | 'replaced') =>
    renderToString(createSSRApp(LostFileScreen, { why, name: 'Thesis', doc: 'a-1', origin: 'http://d', lostFile: { text: () => 'One', openNew: () => {} } }))

  it('says what happened, and offers the text and the way back', async () => {
    const gone = await shown('gone')
    expect(gone).toContain('The file of “Thesis” is gone')
    expect(gone).toContain('put the file back where it was')
    const replaced = await shown('replaced')
    expect(replaced).toContain('The file of “Thesis” was replaced')
    expect(replaced).toContain('claudia has not changed that file')
    for (const screen of [gone, replaced]) {
      expect(screen).toMatch(/role="alertdialog"[^>]*aria-labelledby="lost-title"[^>]*aria-describedby="lost-says"/)
      expect(screen).toContain('Copy the text')
      expect(screen).toContain('Back to the documents')
      expect(screen).not.toContain('Open the new file') // not before the device said that it opens
    }
  })

  it('names the document in the words for each', () => {
    expect(lostFileWords('gone', 'Thesis').says).toHaveLength(2)
    expect(lostFileWords('replaced', 'Thesis').title).toContain('Thesis')
  })
})
