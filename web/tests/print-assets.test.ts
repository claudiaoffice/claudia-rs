// What printing loads from the server (lib/print/assets.ts): the shaping engine, the font catalogue and font files,
// and the hyphenation patterns of a language — each checked by SHA-256 before the layout library sees it.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { dirname, join } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { HARFBUZZ_PIN } from '@claudia/layout'
import { PrintAssets, documentCatalogue, hex, sha256 } from '../app/lib/print/assets'
import type { Face } from '../app/lib/document-fonts'

const layout = join(dirname(new URL(import.meta.url).pathname), '..', '..', 'layout')
// harfbuzzjs is the layout library's own dependency (installed in layout/node_modules by web's postinstall)
const dist = join(layout, 'node_modules', 'harfbuzzjs', 'dist')
const wasm = {
  [`/wasm/${HARFBUZZ_PIN.shaping.file}`]: readFileSync(join(dist, HARFBUZZ_PIN.shaping.file)),
  [`/wasm/${HARFBUZZ_PIN.subset.file}`]: readFileSync(join(dist, HARFBUZZ_PIN.subset.file)),
}
const digest = (b: Uint8Array | string) => createHash('sha256').update(b).digest('hex')
const PATTERNS = '1ba 1be\n'
const EXCEPTIONS = 'ta-ble\n'
const FONT = { family: 'Test Sans', style: 'Regular', weight: 400, italic: false, sha256: 'f'.repeat(64), axes: [], outlines: 'truetype', file: '/api/fonts/' + 'f'.repeat(64) }

/** A server with one listed font (whose file does not match its hash) and one language. */
function serve(routes: Record<string, unknown> = {}) {
  const all: Record<string, unknown> = {
    ...wasm,
    '/api/fonts': { fonts: [FONT], substitutions: {} },
    [FONT.file]: new Uint8Array([1, 2, 3]),
    '/api/hyphenation': {
      languages: [{ tag: 'xx', aliases: [], name: 'Test', licence: 'MIT', patterns: { sha256: digest(PATTERNS), size: 8 }, exceptions: { sha256: digest(EXCEPTIONS), size: 7 } }],
    },
    [`/api/hyphenation/${digest(PATTERNS)}`]: PATTERNS,
    [`/api/hyphenation/${digest(EXCEPTIONS)}`]: EXCEPTIONS,
    ...routes,
  }
  const fetched: string[] = []
  vi.stubGlobal('fetch', async (url: string) => {
    fetched.push(url)
    const body = all[url]
    if (body === undefined) return new Response('no', { status: 404 })
    if (typeof body === 'string' || body instanceof Uint8Array) return new Response(body as BodyInit)
    return new Response(JSON.stringify(body), { headers: { 'content-type': 'application/json' } })
  })
  return fetched
}
afterEach(() => vi.unstubAllGlobals())

describe('print assets', () => {
  it('hashes bytes the way the server names them', async () => {
    expect(await sha256(new TextEncoder().encode('abc'))).toBe(digest('abc'))
    expect(hex(new Uint8Array([0, 255, 16]).buffer)).toBe('00ff10')
  })

  it('loads the shaping engine, the catalogue and the languages, and builds a language’s hyphenator once', async () => {
    const fetched = serve()
    const assets = await PrintAssets.ofServer()
    expect(assets.catalogue.fonts).toHaveLength(1)
    expect(assets.languages.map((l) => l.tag)).toEqual(['xx'])
    const h = await assets.hyphenator('xx-YY')
    expect(h!.points('abababe')).toEqual([1, 3, 5])
    expect(h!.points('table')).toEqual([2])
    expect(await assets.hyphenator('xx')).toBe(h)
    expect(fetched.filter((u) => u.startsWith('/api/hyphenation/'))).toHaveLength(2)
    expect(await assets.hyphenator('fr')).toBeNull()
    expect(await assets.hyphenator(null)).toBeNull()
  })

  it('lays out with the generic families and stand-ins the server sends, in the words of claudia_fonts (E3.13)', async () => {
    const generics = { serif: 'Test Sans', 'sans-serif': 'Test Sans', monospace: 'Test Sans', fallback: 'Test Sans' }
    serve({ '/api/fonts': { fonts: [FONT], substitutions: { Arial: 'Test Sans' }, generics } })
    const assets = await PrintAssets.ofServer()
    expect(assets.catalogue.generics).toEqual(generics)
    expect(assets.resolver.resolve('serif', 400, false, 12000)).toMatchObject({ family: 'Test Sans', how: 'exact', closeness: 'same' })
    expect(assets.resolver.resolve('Arial, sans-serif', 400, false, 12000)).toMatchObject({ family: 'Test Sans', closeness: 'same-widths' })
    serve()
    expect((await PrintAssets.ofServer()).catalogue.generics).toBeUndefined() // an older server: the generated table
  })

  it('refuses a font or patterns that did not arrive intact', async () => {
    serve({ [`/api/hyphenation/${digest(PATTERNS)}`]: 'something else' })
    const assets = await PrintAssets.ofServer()
    await expect(assets.ensure([FONT.sha256])).rejects.toThrow(/did not arrive intact/)
    await expect(assets.ensure(['0'.repeat(64)])).rejects.toThrow(/not in the server's catalogue/)
    await expect(assets.hyphenator('xx')).rejects.toThrow(/did not arrive intact/)
  })

  it('works without hyphenation on the server, and says what is missing otherwise', async () => {
    serve({ '/api/hyphenation': undefined })
    expect((await PrintAssets.ofServer()).languages).toEqual([])
    serve({ '/api/fonts': { fonts: [], substitutions: {} } })
    await expect(PrintAssets.ofServer()).rejects.toThrow(/no fonts to lay out with/)
    serve({ '/api/fonts': undefined })
    await expect(PrintAssets.ofServer()).rejects.toThrow(/lists no fonts/)
  })

  it('lays out with every font the server lists, also one that may only stay on it: a PDF carries the letters it uses (D1059)', async () => {
    const house = { ...FONT, family: 'House Serif', sha256: 'b'.repeat(64), file: `/api/fonts/${'b'.repeat(64)}`, redistributable: false }
    serve({ '/api/fonts': { fonts: [FONT, house], substitutions: {} } })
    const assets = await PrintAssets.ofServer()
    expect(assets.resolver.resolve('House Serif', 400, false, 12000)).toMatchObject({ family: 'House Serif', face: { sha256: 'b'.repeat(64) } })
  })

  it('prints a family the windows draw with CFF files only in a stand-in: layout reads TrueType outlines (owner, 2026-11-30)', async () => {
    serve()
    const assets = await PrintAssets.ofServer()
    const black = { sha256: 'd'.repeat(64), family: 'Segoe UI', style: 'Black', weight: 900, italic: false, axes: [], outlines: 'cff' as const, bytes: new Uint8Array([1]) }
    const printed = assets.withDocument([{ family: 'Segoe UI', file: black }])
    expect(printed.resolver.resolve("'Segoe UI', sans-serif", 900, false, 12000)).toMatchObject({ family: 'Test Sans', how: 'fallback' })
  })

  it('prints a document with the files its windows draw with, never fetching them again (E3.13 h)', async () => {
    const fetched = serve()
    const assets = await PrintAssets.ofServer()
    const carlito = { sha256: 'c'.repeat(64), family: 'Carlito', style: 'Regular', weight: 400, italic: false, axes: [], outlines: 'truetype' as const, bytes: new Uint8Array([9, 9]) }
    const faces: Face[] = [{ family: 'Test Sans', file: { ...carlito, sha256: 'a'.repeat(64), family: 'Test Sans' } }, { family: 'Calibri', file: carlito }]
    const catalogue = documentCatalogue(assets.catalogue, faces)
    expect(catalogue.fonts.map((f) => [f.family, f.sha256])).toEqual([
      ['Test Sans', 'a'.repeat(64)],
      ['Calibri', 'c'.repeat(64)],
    ])
    const printed = assets.withDocument(faces)
    expect(printed.resolver.resolve("Calibri, 'Test Sans', sans-serif", 400, false, 12000)).toMatchObject({ family: 'Calibri', face: { sha256: 'c'.repeat(64) } })
    expect(printed.resolver.resolve('Test Sans', 400, false, 12000)).toMatchObject({ face: { sha256: 'a'.repeat(64) } })
    await expect(printed.ensure(['c'.repeat(64)])).rejects.toThrow(/^Carlito Regular: /) // its own bytes, not a fetch
    expect(fetched.filter((u) => u.startsWith('/api/fonts/'))).toEqual([])
    expect(assets.withDocument([])).toBe(assets)
  })
})
