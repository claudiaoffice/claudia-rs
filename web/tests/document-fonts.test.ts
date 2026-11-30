// The editors draw with the document's font files (E3.13 slice h, specs/fonts/fonts-on-screen.feature): which faces a
// document gets, when the first draw happens, and how a late font swaps in (lib/document-fonts.ts).
import { createHash } from 'node:crypto'
import { describe, expect, it, vi } from 'vitest'
import { descriptors, DocumentFonts, FontFiles, type Face, type FaceHost, type FontFileAnswer, type ShownRow } from '../app/lib/document-fonts'

const bytesOf = (text: string) => new TextEncoder().encode(text)
const hashOf = (text: string) => createHash('sha256').update(text).digest('hex')

/** A font file the server has: its contents are a word, so its hash is easy to name. */
function file(contents: string, family: string, style = 'Regular', weight = 400, italic = false): FontFileAnswer {
  return { sha256: hashOf(contents), family, style, weight, italic, axes: [], outlines: 'truetype', stays_on_server: false, data: Buffer.from(contents).toString('base64') }
}
const FRAUNCES = file('fraunces regular', 'Fraunces')
const FRAUNCES_BOLD = file('fraunces bold', 'Fraunces', 'Bold', 700)
const CARLITO = file('carlito regular', 'Carlito')
const listed = (f: FontFileAnswer) => ({ sha256: f.sha256, style: f.style, weight: f.weight, italic: f.italic })
const row = (family: string, ...files: FontFileAnswer[]): ShownRow => ({ family, shown_with: files.map(listed) })

/** A server whose answers come when the test lets them. */
class Server {
  rows: ShownRow[] = []
  files = new Map<string, FontFileAnswer>()
  asked: string[] = []
  private held = new Map<string, () => void>()

  constructor(...files: FontFileAnswer[]) {
    for (const f of files) this.files.set(f.sha256, f)
  }

  /** Keep the answer for `f` until `release(f)`. */
  hold(f: FontFileAnswer) {
    this.held.set(f.sha256, () => {})
  }

  release(f: FontFileAnswer) {
    this.held.get(f.sha256)!()
  }

  source = {
    rows: async () => this.rows,
    file: async (hash: string) => {
      this.asked.push(hash)
      if (this.held.has(hash)) await new Promise<void>((resolve) => this.held.set(hash, resolve))
      const found = this.files.get(hash)
      if (!found) throw new Error('not_found')
      return found
    },
  }
}

/** The page: the faces it draws with, and each change of it. */
class Page implements FaceHost<Face> {
  drawn: Face[] = []
  swaps: { add: string[]; remove: string[] }[] = []
  async load(face: Face) {
    return face
  }
  swap(add: Face[], remove: Face[]) {
    this.drawn = [...this.drawn.filter((f) => !remove.includes(f)), ...add]
    this.swaps.push({ add: add.map(said), remove: remove.map(said) })
  }
}
const said = (f: Face) => `${f.family}: ${f.file.family} ${f.file.style}`

/** A clock the test moves: `sleep` ends when the test says the time has come. */
function clock() {
  const sleepers: (() => void)[] = []
  return {
    sleep: () => new Promise<void>((resolve) => sleepers.push(resolve)),
    pass: () => sleepers.splice(0).forEach((wake) => wake()),
  }
}
const tick = () => new Promise((resolve) => setTimeout(resolve, 0))

function open(server: Server, files = new FontFiles()) {
  const page = new Page()
  const time = clock()
  let swapped = 0
  const fonts = new DocumentFonts(server.source, page, { files, sleep: time.sleep, swapped: () => swapped++ })
  return { page, time, fonts, swaps: () => swapped }
}

describe('the fonts a document is drawn with', () => {
  it('draws each family with the files it is shown with, a stand-in under the name the styles ask for', async () => {
    const server = new Server(FRAUNCES, FRAUNCES_BOLD, CARLITO)
    server.rows = [row('Fraunces', FRAUNCES, FRAUNCES_BOLD), row('Calibri', CARLITO), row('Segoe UI')]
    const { page, fonts } = open(server)
    await fonts.update(1000)
    expect(page.drawn.map(said).sort()).toEqual(['Calibri: Carlito Regular', 'Fraunces: Fraunces Bold', 'Fraunces: Fraunces Regular'])
    expect(fonts.shown().map((f) => [f.family, f.file.sha256]).sort()).toEqual([
      ['Calibri', CARLITO.sha256],
      ['Fraunces', FRAUNCES_BOLD.sha256],
      ['Fraunces', FRAUNCES.sha256],
    ].sort())
    expect(fonts.shown().find((f) => f.file.style === 'Bold')!.file.bytes).toEqual(bytesOf('fraunces bold'))
  })

  it('waits for fonts that arrive within the second, and draws once when they are here', async () => {
    const server = new Server(FRAUNCES, FRAUNCES_BOLD)
    server.rows = [row('Fraunces', FRAUNCES, FRAUNCES_BOLD)]
    server.hold(FRAUNCES_BOLD)
    const { page, fonts, swaps } = open(server)
    let drawn = false
    const first = fonts.update(1000).then(() => (drawn = true))
    await tick()
    expect(drawn).toBe(false)
    server.release(FRAUNCES_BOLD)
    await first
    expect(page.swaps).toHaveLength(1)
    expect(page.drawn).toHaveLength(2)
    expect(swaps()).toBe(1)
  })

  it('draws after the second with what is here; the late font swaps in once', async () => {
    const server = new Server(FRAUNCES, FRAUNCES_BOLD, CARLITO)
    server.rows = [row('Fraunces', FRAUNCES, FRAUNCES_BOLD), row('Calibri', CARLITO)]
    server.hold(FRAUNCES_BOLD)
    server.hold(CARLITO)
    const files = new FontFiles()
    const { page, time, fonts } = open(server, files)
    const first = fonts.update(1000)
    await files.get(FRAUNCES.sha256, (hash) => server.source.file(hash)) // here and checked, however long that takes
    await tick()
    time.pass()
    await first
    expect(page.swaps).toEqual([{ add: ['Fraunces: Fraunces Regular'], remove: [] }])
    server.release(CARLITO)
    await tick()
    expect(page.swaps).toHaveLength(1) // not one by one
    server.release(FRAUNCES_BOLD)
    await vi.waitFor(() => expect(page.swaps).toHaveLength(2)) // hashing takes as long as the machine needs
    expect(page.swaps[1]!.add.sort()).toEqual(['Calibri: Carlito Regular', 'Fraunces: Fraunces Bold'])
  })

  it('leaves out a font that never arrives or does not arrive intact, and still draws', async () => {
    const broken = { ...FRAUNCES_BOLD, data: Buffer.from('something else').toString('base64') }
    const server = new Server(FRAUNCES, broken)
    server.rows = [row('Fraunces', FRAUNCES, FRAUNCES_BOLD), row('Calibri', CARLITO)] // Carlito cannot be fetched
    const { page, fonts } = open(server)
    await fonts.update(1000)
    expect(page.drawn.map(said)).toEqual(['Fraunces: Fraunces Regular'])
  })

  it('draws as before when the server cannot say what the document is shown with', async () => {
    const server = new Server(FRAUNCES)
    server.source.rows = () => Promise.reject(new Error('unknown_method'))
    const { page, fonts } = open(server)
    await fonts.update(1000)
    expect(page.swaps).toEqual([])
  })

  it('fetches each file once for the page, and a document whose fonts are drawn does not wait for them', async () => {
    const server = new Server(FRAUNCES)
    server.rows = [row('Fraunces', FRAUNCES)]
    const files = new FontFiles()
    const one = open(server, files)
    await one.fonts.update(1000)
    const again = open(server, files)
    await again.fonts.update(1000)
    expect(server.asked).toEqual([FRAUNCES.sha256])
    await again.fonts.update(1000) // the clock never passes: it does not wait
    expect(again.page.swaps).toHaveLength(1)
  })

  it('takes a font away in the same change that brings the one the document is now shown with', async () => {
    const server = new Server(FRAUNCES, CARLITO)
    server.rows = [row('Fraunces', FRAUNCES)]
    const { page, fonts } = open(server)
    await fonts.update(1000)
    server.rows = [row('Calibri', CARLITO)]
    await fonts.update()
    expect(page.swaps[1]).toEqual({ add: ['Calibri: Carlito Regular'], remove: ['Fraunces: Fraunces Regular'] })
    expect(page.drawn.map(said)).toEqual(['Calibri: Carlito Regular'])
  })

  it('forgets what an older update brings late when a newer one has started', async () => {
    const server = new Server(FRAUNCES, CARLITO)
    server.rows = [row('Fraunces', FRAUNCES)]
    server.hold(FRAUNCES)
    const { page, time, fonts } = open(server)
    const first = fonts.update(1000)
    await tick()
    time.pass()
    await first
    server.rows = [row('Calibri', CARLITO)]
    await fonts.update()
    server.release(FRAUNCES)
    await tick()
    expect(page.drawn.map(said)).toEqual(['Calibri: Carlito Regular'])
  })
})

describe('closing a document', () => {
  it('takes its faces off the page, and draws nothing that arrives after', async () => {
    const server = new Server(FRAUNCES, CARLITO)
    server.rows = [row('Fraunces', FRAUNCES), row('Calibri', CARLITO)]
    server.hold(CARLITO)
    const { page, time, fonts } = open(server)
    const first = fonts.update(1000)
    await tick()
    time.pass()
    await first
    fonts.close()
    server.release(CARLITO)
    await tick()
    expect(page.drawn).toEqual([])
    expect(fonts.shown()).toEqual([])
  })
})

describe('a face for the browser', () => {
  it('covers the weights of a variable font and says its slant', () => {
    expect(descriptors({ weight: 400, italic: false, axes: [{ tag: 'wght', min: 100, default: 400, max: 900 }] })).toEqual({ weight: '100 900', style: 'normal' })
    expect(descriptors({ weight: 700, italic: true, axes: [] })).toEqual({ weight: '700', style: 'italic' })
  })
})
