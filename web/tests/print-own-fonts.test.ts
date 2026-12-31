// claudia's own fonts (E18.10, D3290): files of the web build, pinned with their licences, that a device prints with. No
// server lists them, nothing else is fetched, and the internet is not asked for anything.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { HARFBUZZ_PIN, readSfnt, writePdf } from '@claudia/layout'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { PrintAssets } from '~/lib/print/assets'
import { pageSvg } from '~/lib/print/paint'
import own from '~/lib/print/own-fonts.json'
import { DEFAULT_PAGE } from '~/lib/print/setup'
import { textSource } from '~/lib/print/source'
import type { ComposesWindowSession } from '~/lib/window-session'

const path = (relative: string) => fileURLToPath(new URL(relative, import.meta.url))
const PUBLIC = path('../public')
const HARFBUZZ = path('../../layout/node_modules/harfbuzzjs/dist')
const digest = (bytes: Uint8Array) => createHash('sha256').update(bytes).digest('hex')
const [inter] = own.fonts

/** A device that has the files of the web build and nothing else; `asked` is every address that was asked for. */
function onlyTheWebBuild(replaced: Record<string, Uint8Array> = {}) {
  const wasm = [HARFBUZZ_PIN.shaping.file, HARFBUZZ_PIN.subset.file]
  const files = new Map<string, Uint8Array>([
    ...wasm.map((file): [string, Uint8Array] => [`/wasm/${file}`, readFileSync(join(HARFBUZZ, file))]),
    ...own.fonts.map(({ file }): [string, Uint8Array] => [file, readFileSync(join(PUBLIC, file))]),
    ...Object.entries(replaced),
  ])
  const asked: string[] = []
  vi.stubGlobal('fetch', async (url: string) => {
    asked.push(url)
    const file = files.get(url)
    if (!file) throw new TypeError(`${url} can't be reached`)
    return new Response(file as BodyInit)
  })
  return { asked, files }
}
afterEach(() => vi.unstubAllGlobals())

/** A window on a text of a device: one style that says nothing, no language, and no server that has fonts for it. */
function deviceWindow(texts: string[], css: Record<string, string> = {}): ComposesWindowSession {
  const nothing = { lists: [], schemes: [], objects: {}, shapes: {}, images: {}, containers: {} }
  const state = {
    doc: 'Report',
    paragraphs: texts.map((text, i) => ({ id: `p${i}`, style: 'body', text, runs: [] })),
    styles: { body: { id: 'body', based_on: null, resolved: css, heading: null } },
    page: { ...DEFAULT_PAGE, page_numbers: true },
    language: undefined,
    ...nothing,
  }
  return { state, fonts: null, readOnly: false } as unknown as ComposesWindowSession
}

describe('claudia’s own fonts', () => {
  it('are the starter fonts of the same name, with what the file says about itself, and carry their licence', () => {
    const starter = JSON.parse(readFileSync(path('../../tests/fixtures/fonts/starter.lock.json'), 'utf8')).collections.flatMap((c: { files: object[] }) => c.files)
    for (const font of own.fonts) {
      const bytes = readFileSync(join(PUBLIC, font.file))
      expect(starter).toContainEqual(expect.objectContaining({ url: font.source, sha256: font.sha256, size: bytes.length }))
      expect(font.size).toBe(bytes.length)
      expect(font.file).toContain(font.sha256.slice(0, 8)) // a new file has a new address, so no browser keeps the old one
      const { axes, weight, outlines } = readSfnt(bytes)
      expect({ axes, weight, outlines }).toEqual({ axes: font.axes, weight: font.weight, outlines: font.outlines })
      expect(starter).toContainEqual(expect.objectContaining({ url: font.licence.source, sha256: font.licence.sha256 }))
      expect(digest(readFileSync(join(PUBLIC, font.licence.file)))).toBe(font.licence.sha256)
    }
  })

  it('stop the build when one is damaged, missing or not pinned', () => {
    const folder = mkdtempSync(join(tmpdir(), 'own-fonts-'))
    const check = () => {
      try {
        execFileSync(process.execPath, [path('../scripts/own-fonts.mjs'), folder], { stdio: 'pipe' })
        return ''
      } catch (failed) {
        return String((failed as { stderr: Buffer }).stderr)
      }
    }
    try {
      cpSync(join(PUBLIC, 'fonts'), join(folder, 'fonts'), { recursive: true })
      expect(check()).toBe('')
      writeFileSync(join(folder, 'fonts', 'other.ttf'), 'x')
      expect(check()).toContain('/fonts/other.ttf has no pin')
      rmSync(join(folder, 'fonts', 'other.ttf'))
      writeFileSync(join(folder, inter!.licence.file), 'free for all')
      expect(check()).toContain('/fonts/inter/OFL.txt has SHA-256')
      rmSync(join(folder, 'fonts'), { recursive: true })
      expect(check()).toContain(`${inter!.file} is missing`)
    } finally {
      rmSync(folder, { recursive: true })
    }
  })
})

describe('printing a text on a device', () => {
  it('[must not break: E18.10] lays out pages and writes the PDF with nothing but the files of the web build', async () => {
    // The key risk of E18.10's printing: a page that needs a server's fonts or the internet can't be printed on a train.
    const { asked, files } = onlyTheWebBuild()
    const source = textSource(deviceWindow(['Grüße, Žofie', ...Array.from({ length: 90 }, (_, i) => `Line ${i}`)]))
    const assets = await source.assets()
    const pages = await source.layOut(assets)
    expect(pages.list.pages.length).toBeGreaterThan(1)
    expect(pages.notes).toEqual([])
    const pdf = writePdf(pages.list.pages, assets.fonts, () => undefined, { title: 'Report' })
    expect(new TextDecoder('latin1').decode(pdf.slice(0, 5))).toBe('%PDF-')
    expect([...asked].sort()).toEqual([...files.keys()].sort())
  })

  it('names the signs its fonts do not have, and the preview shows a box for each as the PDF does', async () => {
    onlyTheWebBuild()
    const source = textSource(deviceWindow(['Hello 你好 🙂 there']))
    const pages = await source.layOut(await source.assets())
    expect(pages.notes).toEqual([{ kind: 'signs', reason: 'the font has no letters for {signs}', values: { signs: '你 好 🙂' } }])
    const shown = pageSvg(pages.list.pages[0]!, () => undefined)
    expect(shown).not.toMatch(/[你好🙂]/u) // the browser would draw them with a font of the computer
    expect(shown.match(/<path/g)).toHaveLength(3)
    expect(shown).toContain('>there</text>')
  })

  it('breaks no words and says nothing about it, whatever a style asks for', async () => {
    onlyTheWebBuild()
    const source = textSource(deviceWindow(['Donaudampfschifffahrtsgesellschaft '.repeat(9)], { hyphens: 'auto' }))
    const assets = await source.assets()
    expect(assets.hyphenates).toBe(false)
    expect(await assets.hyphenator('de')).toBeNull()
    expect((await source.layOut(assets)).notes).toEqual([])
  })

  it('draws whatever family a style asks for with a font of claudia', async () => {
    onlyTheWebBuild()
    const assets = await PrintAssets.own()
    for (const family of ['Inter', 'serif', 'monospace', 'Papyrus']) expect(assets.resolver.resolve(family, 700, true, 12000)).toMatchObject({ family: 'Inter' })
  })

  it('refuses a font that is not the pinned one', async () => {
    onlyTheWebBuild({ [inter!.file]: new Uint8Array([1, 2, 3]) })
    const assets = await PrintAssets.own()
    await expect(assets.ensure([inter!.sha256])).rejects.toThrow(/Inter Regular did not arrive intact/)
  })
})
