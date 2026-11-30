// The editors draw a document with the font files it is shown with on its server (E3.13 slice h; D1045, D1046): the
// files `fonts_in_document` lists for each family (`shown_with`: the family's own, or for a stand-in the stand-in's), fetched
// once per page through the document's own connection (`font_file`), checked by SHA-256 and registered under the
// family name the styles ask for, so CSS `font-family` draws with them and a stand-in breaks lines with the same
// widths. The print preview lays out with the very same bytes (`shown()`, print/assets.ts).
//
// The first draw waits for the fonts at most `WAIT_MS` (the owner's one second); a font that arrives later swaps in,
// all late ones together and once, keeping the line the person reads. A font that never arrives is not drawn: the
// style's own `font-family` list falls back as before. Pure logic: the browser's FontFace and the page are behind
// `FaceHost` (font-faces.ts).
import type { Axis } from '@claudia/layout'
import { sha256 } from './print/assets'
import { fromBase64 } from './print/document'

/** How long the first draw waits for the document's fonts (the owner's decision of 2026-11-30). */
export const WAIT_MS = 1000

/** A file as `fonts_in_document` lists it. */
export interface ListedFile {
  sha256: string
  style: string
  weight: number
  italic: boolean
}

/** What this module reads of a `fonts_in_document` row: the family the styles ask for and the files it is shown
 *  with here (none for a missing font). The Fonts… dialog reads more of it. */
export interface ShownRow {
  family: string
  shown_with: ListedFile[]
}

/** What `font_file` answers: the file's own family and style, its variation axes, whether it may only stay on its
 *  server (drawn on screen, never put into a PDF, D1059), and its bytes as base64. */
export interface FontFileAnswer extends ListedFile {
  family: string
  axes: Axis[]
  outlines: 'truetype' | 'cff'
  stays_on_server: boolean
  data: string
}

/** A font file that arrived intact. */
export interface FontFile extends Omit<FontFileAnswer, 'data'> {
  bytes: Uint8Array
}

/** A file drawn under the name of the family a document asks for. */
export interface Face {
  family: string
  file: FontFile
}

/** Where faces are drawn: the browser's FontFace API and the page, or a test's record of it. */
export interface FaceHost<H> {
  /** Make a face ready to draw with (decoded, not yet used by the page). */
  load(face: Face): Promise<H>
  /** Start drawing with `add` and stop drawing with `remove`, in one change of the page, the line the person reads
   *  staying where it is. */
  swap(add: H[], remove: H[]): void
}

/** The CSS descriptors of a face: the weights it covers (a range for a variable font) and its slant. */
export function descriptors(file: Pick<FontFile, 'weight' | 'italic' | 'axes'>): { weight: string; style: string } {
  const wght = file.axes.find((a) => a.tag === 'wght')
  return { weight: wght ? `${wght.min} ${wght.max}` : String(file.weight), style: file.italic ? 'italic' : 'normal' }
}

/** The files of the page, by hash: each fetched once, whichever document or print asks for it. */
export class FontFiles {
  private files = new Map<string, Promise<FontFile>>()

  /** The file `hash` names, fetched with `fetch` unless it is here; rejects when it cannot be had intact (and is
   *  then asked again next time). */
  get(hash: string, fetch: (hash: string) => Promise<FontFileAnswer>): Promise<FontFile> {
    let file = this.files.get(hash)
    if (!file) {
      file = (async () => {
        const { data, ...answer } = await fetch(hash)
        const bytes = fromBase64(data)
        if (answer.sha256 !== hash || (await sha256(bytes)) !== hash) throw new Error(`font ${hash.slice(0, 12)}… did not arrive intact`)
        return { ...answer, bytes }
      })()
      this.files.set(hash, file)
      file.catch(() => this.files.delete(hash))
    }
    return file
  }
}

/** The one set of files of this page. */
export const pageFontFiles = new FontFiles()

/** Where a document's rows and files come from: its connection. */
export interface FontSource {
  rows(): Promise<ShownRow[]>
  file(hash: string): Promise<FontFileAnswer>
}

const keyOf = (family: string, hash: string) => `${family.toLowerCase()}\u0000${hash}`

/** A face loaded for drawing, under its key (family and hash). */
interface Ready<H> {
  key: string
  face: Face
  handle: H
}

/** The faces of one open document. */
export class DocumentFonts<H> {
  private drawn = new Map<string, Ready<H>>()
  private round = 0

  constructor(
    private readonly source: FontSource,
    private readonly host: FaceHost<H>,
    private readonly options: { files?: FontFiles; sleep?: (ms: number) => Promise<void>; swapped?: () => void } = {},
  ) {}

  /** The faces drawn now, for the print preview to lay out with the same files. */
  shown(): Face[] {
    return [...this.drawn.values()].map((d) => d.face)
  }

  /**
   * Draw with the fonts the document is shown with now. With `wait` (the first draw): resolves once they are all
   * drawn, or after `wait` ms with those that are here by then; the others swap in together when they have all
   * arrived. Without: resolves when they are all here and swapped in. A newer update makes an older one's late fonts
   * moot. A source that cannot say leaves the faces as they are.
   */
  async update(wait?: number): Promise<void> {
    const round = ++this.round
    const ready: Ready<H>[] = []
    const done = this.source.rows().then(
      async (rows) => {
        await this.load(round, rows, ready)
        return rows
      },
      () => null,
    )
    if (wait !== undefined && !(await Promise.race([done.then(() => true), this.sleep(wait).then(() => false)]))) {
      this.show(round, ready.splice(0), null)
      void done.then((rows) => rows && this.show(round, ready.splice(0), rows))
      return
    }
    const rows = await done
    if (rows) this.show(round, ready.splice(0), rows)
  }

  /** Load the faces of `rows` that are not drawn yet into `ready`, as each arrives; a face that cannot be had is left
   *  out (its style's own fallback draws). */
  private async load(round: number, rows: ShownRow[], ready: Ready<H>[]): Promise<void> {
    const files = this.options.files ?? pageFontFiles
    const wanted = new Map(rows.flatMap((row) => row.shown_with.map((f) => [keyOf(row.family, f.sha256), { family: row.family, hash: f.sha256 }] as const)))
    await Promise.all(
      [...wanted].map(async ([key, { family, hash }]) => {
        if (this.drawn.has(key)) return
        try {
          const face = { family, file: await files.get(hash, (h) => this.source.file(h)) }
          const handle = await this.host.load(face)
          if (round === this.round) ready.push({ key, face, handle })
        } catch {
          // not drawn: the style's fallback is
        }
      }),
    )
  }

  /** Swap in `ready`, and with `rows` (the update is complete) take out the faces they no longer ask for. */
  private show(round: number, ready: Ready<H>[], rows: ShownRow[] | null) {
    if (round !== this.round) return
    const keep = rows && new Set(rows.flatMap((r) => r.shown_with.map((f) => keyOf(r.family, f.sha256))))
    const gone = keep ? [...this.drawn].filter(([key]) => !keep.has(key)) : []
    if (!ready.length && !gone.length) return
    for (const [key] of gone) this.drawn.delete(key)
    for (const r of ready) this.drawn.set(r.key, r)
    this.host.swap(
      ready.map((r) => r.handle),
      gone.map(([, d]) => d.handle),
    )
    this.options.swapped?.()
  }

  /** The document is closed: its faces leave the page (another document may draw the same family with other files),
   *  and what is still on its way is not drawn. */
  close(): void {
    this.round++
    const gone = [...this.drawn.values()].map((d) => d.handle)
    this.drawn.clear()
    if (gone.length) this.host.swap([], gone)
  }

  private sleep(ms: number): Promise<void> {
    return this.options.sleep ? this.options.sleep(ms) : new Promise((resolve) => setTimeout(resolve, ms))
  }
}
