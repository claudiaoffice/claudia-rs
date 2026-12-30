// What printing needs besides the document: HarfBuzz as WebAssembly (D903) and fonts. A device prints with claudia's own
// fonts, files of the web build (D3290). The windows that still run on a server take the fonts it lists (D905) and its
// hyphenation patterns (D913). Everything is checked by SHA-256 before the layout library sees it, and kept for the
// life of the page: a font file never changes under its hash.
import { type Catalogue, FontResolver, FontSet, HARFBUZZ_PIN, HarfBuzz, type HyphenationEntry, Hyphenator, pickHyphenation, readSfnt, UnusableFont } from '@claudia/layout'

import type { Face } from '../document-fonts'
import { translate as t } from '../i18n'
import ownFonts from './own-fonts.json'

// Copied into public/wasm by `npm run build` (and `dev`) from harfbuzzjs, checked there and again here (D903).
const shapingUrl = `/wasm/${HARFBUZZ_PIN.shaping.file}`
const subsetUrl = `/wasm/${HARFBUZZ_PIN.subset.file}`

export const hex = (buf: ArrayBuffer): string => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('')
export const sha256 = async (bytes: Uint8Array): Promise<string> => hex(await crypto.subtle.digest('SHA-256', bytes as unknown as ArrayBuffer))

async function bytesOf(url: string): Promise<Uint8Array> {
  const answer = await fetch(url, { credentials: 'same-origin' })
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`)
  return new Uint8Array(await answer.arrayBuffer())
}

/** A font as `GET /api/fonts` lists it, and as `own-fonts.json` pins it. */
export interface ListedFont {
  family: string
  style: string
  weight: number
  italic: boolean
  sha256: string
  axes: { tag: string; min: number; default: number; max: number }[]
  outlines: 'truetype' | 'cff'
  file: string
}

/** `catalogue` with the faces a document's windows draw with (E3.13 slice h): a family they draw is laid out with
 *  those very files and no other of the catalogue's; a stand-in's file under the name the document asks for. */
export function documentCatalogue(catalogue: Catalogue, faces: readonly Face[]): Catalogue {
  const own = new Set(faces.map((f) => f.family.toLowerCase()))
  return {
    ...catalogue,
    fonts: [
      ...catalogue.fonts.filter((f) => !own.has(f.family.toLowerCase())),
      ...faces.map(({ family, file }) => ({ family, style: file.style, weight: file.weight, italic: file.italic, sha256: file.sha256, axes: file.axes, outlines: file.outlines })),
    ],
  }
}

/** claudia's own fonts as a catalogue (D3290). There is one family yet, so it stands for the generic ones too. */
function ownCatalogue(): Catalogue & { fonts: ListedFont[] } {
  const fonts = ownFonts.fonts.map(({ family, style, weight, italic, sha256, axes, outlines, file }): ListedFont => ({ family, style, weight, italic, sha256, axes, outlines: outlines as ListedFont['outlines'], file }))
  const { family } = fonts[0]!
  return { fonts, substitutions: {}, generics: { serif: family, 'sans-serif': family, monospace: family, fallback: family } }
}

/** The shaping engine, from the files of the web build. `Error` with a message for people if it can't be had. */
async function shapingEngine(): Promise<HarfBuzz> {
  if (!globalThis.crypto?.subtle) throw new Error(t('printing needs a secure connection (https, or this computer)'))
  const [shaping, subset] = await Promise.all([bytesOf(shapingUrl), bytesOf(subsetUrl)])
  return HarfBuzz.load({ shaping, subset }, sha256)
}

/** The fonts and the shaping engine of one page, loaded once. */
export class PrintAssets {
  private constructor(
    readonly fonts: FontSet,
    readonly resolver: FontResolver,
    readonly catalogue: Catalogue,
    private readonly listed: Map<string, ListedFont>,
    /** whether words are hyphenated at all: not on a device, until a text has a language there */
    readonly hyphenates: boolean,
    /** the languages the server has hyphenation patterns for (empty for a server without any) */
    readonly languages: readonly HyphenationEntry[],
    /** the files a document's windows draw with, by hash (they arrived intact through its connection) */
    private readonly drawn: ReadonlyMap<string, Face['file']> = new Map(),
    private readonly files = new Map<string, Promise<void>>(),
    private readonly hyphenators = new Map<string, Promise<Hyphenator>>(),
  ) {}

  /** These assets as a document is printed with them: with the files its windows draw with (`documentCatalogue`), so
   *  screen and print use one file (E3.13 slice h, D1046). */
  withDocument(faces: readonly Face[]): PrintAssets {
    if (!faces.length) return this
    const catalogue = documentCatalogue(this.catalogue, faces)
    const drawn = new Map(faces.map((f) => [f.file.sha256, f.file]))
    return new PrintAssets(this.fonts, new FontResolver(catalogue), catalogue, this.listed, this.hyphenates, this.languages, drawn, this.files, this.hyphenators)
  }

  /** What a device prints with: the shaping engine and claudia's own fonts, all of them files of the web build. No
   *  server and no internet is asked, and no word is hyphenated. */
  static async own(): Promise<PrintAssets> {
    const catalogue = ownCatalogue()
    return new PrintAssets(new FontSet(await shapingEngine()), new FontResolver(catalogue), catalogue, new Map(catalogue.fonts.map((f) => [f.sha256, f])), false, [])
  }

  /** Load the shaping engine and the server's catalogue. `Error` with a message for people if either fails. */
  static async ofServer(): Promise<PrintAssets> {
    const [harfbuzz, listing, hyphenation] = await Promise.all([
      shapingEngine(),
      fetch('/api/fonts', { credentials: 'same-origin' }).then((r) => (r.ok ? r.json() : Promise.reject(new Error(t('the server lists no fonts ({status})', { status: r.status }))))),
      // a server without patterns (or an older one) hyphenates nothing; the preview says so
      fetch('/api/hyphenation', { credentials: 'same-origin' })
        .then((r) => (r.ok ? r.json() : { languages: [] }))
        .catch(() => ({ languages: [] })),
    ])
    const fonts: ListedFont[] = listing.fonts ?? []
    if (!fonts.length) throw new Error(t('the server has no fonts to lay out with; its administrator can add some (python -m claudia_fonts fetch)'))
    // the stand-ins and generic families as the server says (claudia_core.stand_ins, E3.13); an older server
    // sends no generics, and the layout library then uses its generated copy of the same table
    const catalogue: Catalogue = { fonts, substitutions: listing.substitutions ?? {}, ...(listing.generics ? { generics: listing.generics } : {}) }
    const languages: HyphenationEntry[] = Array.isArray(hyphenation?.languages) ? hyphenation.languages : []
    return new PrintAssets(new FontSet(harfbuzz), new FontResolver(catalogue), catalogue, new Map(fonts.map((f) => [f.sha256, f])), true, languages)
  }

  /** Fetch, check and register the font files `hashes` names (those already here are not fetched again). */
  async ensure(hashes: readonly string[]): Promise<void> {
    await Promise.all(
      hashes.map((h) => {
        let pending = this.files.get(h)
        if (!pending) {
          pending = (async () => {
            const { family, style, bytes } = this.drawn.get(h) ?? (await this.fetchListed(h))
            try {
              this.fonts.add(h, bytes)
            } catch (e) {
              if (e instanceof UnusableFont) throw new Error(`${family} ${style}: ${e.message}`, { cause: e })
              throw e
            }
          })()
          this.files.set(h, pending)
          pending.catch(() => this.files.delete(h))
        }
        return pending
      }),
    )
  }

  /** A font file of the catalogue, fetched from its address and checked. */
  private async fetchListed(h: string): Promise<{ family: string; style: string; bytes: Uint8Array }> {
    const listed = this.listed.get(h)
    if (!listed) throw new Error(t('font {hash}… is not in the server\'s catalogue', { hash: h.slice(0, 12) }))
    const bytes = await bytesOf(listed.file)
    if ((await sha256(bytes)) !== h) throw new Error(t('the font {family} {style} did not arrive intact', { family: listed.family, style: listed.style }))
    return { family: listed.family, style: listed.style, bytes }
  }

  /** The hyphenation patterns for `language` (a BCP 47 tag), fetched and checked once; `null` if the server has
   *  none for it. */
  async hyphenator(language: string | null | undefined): Promise<Hyphenator | null> {
    const entry = pickHyphenation(this.languages, language ?? undefined)
    if (!entry) return null
    let pending = this.hyphenators.get(entry.patterns.sha256)
    if (!pending) {
      const text = async (file: { sha256: string }) => {
        const bytes = await bytesOf(`/api/hyphenation/${file.sha256}`)
        if ((await sha256(bytes)) !== file.sha256) throw new Error(t('the hyphenation patterns for {name} did not arrive intact', { name: entry.name }))
        return new TextDecoder().decode(bytes)
      }
      pending = Promise.all([text(entry.patterns), entry.exceptions ? text(entry.exceptions) : Promise.resolve('')]).then(([p, e]) => new Hyphenator(entry.patterns.sha256, p, e))
      this.hyphenators.set(entry.patterns.sha256, pending)
      pending.catch(() => this.hyphenators.delete(entry.patterns.sha256))
    }
    return pending
  }

  /** The axes of a registered font (for drawing it with the same variations in the page). */
  axesOf(hash: string) {
    return readSfnt(this.fonts.bytes(hash)).axes
  }
}

/** `load` for the whole page: loaded once, and tried again next time if it failed. */
function once(load: () => Promise<PrintAssets>): () => Promise<PrintAssets> {
  let shared: Promise<PrintAssets> | null = null
  return () => {
    if (!shared) {
      shared = load()
      shared.catch(() => (shared = null))
    }
    return shared
  }
}
/** The page's one set of assets with claudia's own fonts. */
export const ownPrintAssets = once(() => PrintAssets.own())
/** The page's one set of assets with the fonts of its server. */
export const serverPrintAssets = once(() => PrintAssets.ofServer())
