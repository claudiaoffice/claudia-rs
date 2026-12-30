// Signs that a font does not have (E18.10, D3291): each is a drawn box on the page and is named in a note, for every app.
import { beforeAll, describe, expect, it } from 'vitest'
import { DEFAULT_SHEET_PRINT, layoutSheet, type SheetDocument } from '../src/apps/computes'
import { layoutSlides, type SlideDocument } from '../src/apps/creates'
import { layoutText, type TextDocument } from '../src/apps/composes'
import type { Note } from '../src/apps/objects'
import { type DisplayPage, type GlyphRun, type PathItem, walk } from '../src/display/list'
import type { FontSet } from '../src/fonts/fontset'
import type { FontResolver } from '../src/fonts/resolve'
import { writePdf } from '../src/pdf/writer'
import { paragraphStyleFromCss } from '../src/text/css'
import { layoutParagraph } from '../src/text/paragraph'
import { readPdf } from './pdf'
import { world } from './world'

let fonts: FontSet
let resolver: FontResolver
beforeAll(async () => ({ fonts, resolver } = await world()))

const PAGE = { paper: 'a4', width: 595276, height: 841890, orientation: 'portrait' as const, margins: [70866, 70866, 70866, 70866] as [number, number, number, number], page_numbers: false }
/** A text as a device has it: one style that says nothing, so that Inter draws it. */
const doc = (texts: string[], extra: Partial<TextDocument> = {}): TextDocument => ({
  paragraphs: texts.map((text, i) => ({ id: `p${i}`, style: 'body', text })),
  styles: [{ id: 'body', based_on: null, resolved: {} }],
  page: PAGE,
  ...extra,
})
const INTER = () => resolver.resolve('Inter', 400, false, 12000)!.face
const layOut = (...texts: string[]) => layoutText(doc(texts), fonts, resolver)
const signs = (notes: readonly Note[]) => notes.filter((n) => n.kind === 'signs').map((n) => n.values)
const items = (pages: readonly DisplayPage[]) => pages.flatMap((p) => [...walk(p.items)])
const runs = (pages: readonly DisplayPage[]) => items(pages).filter((i): i is GlyphRun => i.kind === 'glyphs')
const boxes = (pages: readonly DisplayPage[]) => items(pages).filter((i): i is PathItem => i.kind === 'path')
const pdfText = async (pages: readonly DisplayPage[]) => {
  const read = await readPdf(writePdf(pages, fonts, () => undefined, { title: 'Report' }))
  return read.pages.map((p) => p.items.map((i) => i.str).join('')).join('\n')
}

describe('signs that the font of a text does not have', () => {
  it('[must not break: E18.10] are named in a note, each once and in the order of the text', () => {
    // The key risk of E18.10's fonts: a word goes missing on paper and nobody says so.
    const { notes } = layOut('Hello 你好, 好 you 🙂', 'and 🙂 again, with ☐')
    expect(notes).toEqual([{ kind: 'signs', reason: 'the font has no letters for {signs}', values: { signs: '你 好 🙂 ☐' } }])
  })

  it.each([
    ['a family', '👨‍👩‍👧'],
    ['a flag', '🇩🇪'],
    ['a flag of a region', '🏴\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}'],
    ['a skin tone', '👍🏽'],
    ['a key', '1️⃣'],
    ['a syllable with its vowel', 'दी'],
  ])('are named whole: %s', (_, sign) => {
    const out = layOut(`before ${sign} after${sign}`)
    expect(signs(out.notes)).toEqual([{ signs: sign }])
    expect(boxes(out.list.pages)).toHaveLength(2)
  })

  it('are listed up to twenty, with the number of the others', () => {
    const many = Array.from({ length: 23 }, (_, i) => String.fromCodePoint(0x4e00 + i))
    const { notes } = layOut(many.join(''))
    expect(notes).toEqual([{ kind: 'signs', reason: 'the font has no letters for {signs} and {more} more', values: { signs: many.slice(0, 20).join(' '), more: 3 } }])
    expect(signs(layOut(many.slice(0, 20).join('')).notes)).toEqual([{ signs: many.slice(0, 20).join(' ') }])
  })

  it('are named in the order they are read where a word runs from right to left', () => {
    const out = layOut('שלום')
    expect(signs(out.notes)).toEqual([{ signs: 'ש ל ו ם' }])
  })

  it('leave out what nobody sees', async () => {
    const out = layOut('a\tb a\u200Db a\u200Cb a\u200Bb a\uFEFFb a\u200Eb a\u00ADb a\u2060b a\u2003b a\u3000b ❤️', 'one\ntwo\r\nthree\u2028four', 'a\u0001b a\u007Fb a\u009Cb \u0002 c')
    expect(out.notes).toEqual([])
    expect(boxes(out.list.pages)).toEqual([])
    expect(runs(out.list.pages).flatMap((r) => r.glyphs).filter((g) => g.gid === 0)).toEqual([])
    expect(await pdfText(out.list.pages)).toMatch(/ab\s*ab\s*ab\s*c$/)
  })

  it('keeps the places in a text that has control characters', () => {
    const { style } = paragraphStyleFromCss({}, resolver, fonts)!
    const text = 'x\u0001y\u00ADz end'
    const words = layoutParagraph(fonts, style, text, 400000).lines[0]!.words
    expect(words.map((w) => [w.text, w.offset, w.length])).toEqual([
      ['xyz', 0, 5],
      ['end', 6, 3],
    ])
  })

  it('stand as a box in their place, and the letters round them stay where they were', () => {
    const out = layOut('ab🙂cd')
    const [before, after] = runs(out.list.pages)
    const [box] = boxes(out.list.pages)
    expect([before!.text, after!.text]).toEqual(['ab', 'cd'])
    expect(after!.glyphs.map((g) => g.chars)).toEqual(['c', 'd'])
    expect(after!.glyphs[0]!.dx).toBe(0)
    const xs = box!.ops.flatMap((op) => (op[0] === 'Z' ? [] : [op[1] as number]))
    const ys = box!.ops.flatMap((op) => (op[0] === 'Z' ? [] : [op[2] as number]))
    expect(Math.min(...xs)).toBeGreaterThan(before!.x + before!.glyphs.at(-1)!.dx)
    expect(Math.max(...xs)).toBeLessThanOrEqual(after!.x)
    expect(Math.max(...xs) - Math.min(...xs)).toBeGreaterThan(before!.size / 4)
    expect(Math.max(...ys)).toBeLessThanOrEqual(before!.y)
    expect(box).toMatchObject({ fill: null, stroke: before!.color })
    expect(after!.x).toBeGreaterThan(before!.x)
  })

  it('leave the rest to be printed, searched and copied', async () => {
    expect(await pdfText(layOut('Grüße 你好 Žofie 🙂 end').list.pages)).toMatch(/^Grüße\s+Žofie\s+end$/)
  })

  it('are named in a presentation, words in a picture among them', () => {
    const object = { w: 400, h: 100, style: 'body-text', rotation: 0, x: 0, y: 0 }
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="40"><text x="5" y="20">ok\u0085 好吗</text></svg>'
    const slides = {
      slides: [
        {
          id: 's1',
          objects: [
            { ...object, id: 'o1', kind: 'text', ref: null, paragraph: { style: 'body-text', text: 'Hi 你' }, anchor: { kind: 'slide', holder: 's1', x: 0, y: 0 } },
            { ...object, id: 'o2', kind: 'image', ref: 'pic', paragraph: null, anchor: { kind: 'slide', holder: 's1', x: 0, y: 200 } },
          ],
        },
      ],
      styles: [{ id: 'body-text', based_on: null, resolved: {} }],
      images: [{ id: 'pic', format: 'svg', svg }],
      print: { layout: 'slides', page: PAGE },
    } as unknown as SlideDocument
    expect(signs(layoutSlides(slides, fonts, resolver).notes)).toEqual([{ signs: '你 好 吗' }])
  })

  it('are named in a workbook', () => {
    const sheets: SheetDocument = {
      sheets: [{ kind: 'sheet', id: 't', name: 'Costs', area: null, print: DEFAULT_SHEET_PRINT, cells: [{ row: 0, col: 0, text: '好 1', style: 'body-text' }], objects: [], rowHeights: [], colWidths: [] }],
      styles: [{ id: 'body-text', based_on: null, resolved: {} }],
      page: PAGE,
    }
    expect(signs(layoutSheet(sheets, fonts, resolver).notes)).toEqual([{ signs: '好' }])
  })
})

describe('accents above and below each other', () => {
  it('are laid out where the font puts them, in the text and in the PDF', async () => {
    const out = layOut('q\u0323\u0301 and a\u0301\u0302\u0323')
    expect(out.notes).toEqual([])
    expect(runs(out.list.pages).flatMap((r) => r.glyphs).some((g) => (g.rise ?? 0) > 0)).toBe(true)
    const pdf = writePdf(out.list.pages, fonts, () => undefined, { title: 'x' }, { compress: false })
    expect(new TextDecoder('latin1').decode(pdf)).toMatch(/\] TJ [\d.]+ Ts \[<[0-9A-F]{4}>\] TJ 0 Ts \[/)
    expect((await pdfText(out.list.pages)).normalize('NFD')).toMatch(/^q\u0323\u0301\s*and\s*a\u0323\u0301\u0302$/)
  })

  it('leave plain letters searchable: a letter does not take the accents of another place along', async () => {
    expect((await pdfText(layOut('q\u0323\u0301 a\u200Db ❤️ 1\u00A0/\u00A02 quite able').list.pages)).normalize('NFD')).toMatch(/^q\u0323\u0301\s*ab\s*❤\uFE0F?\s*1\s\/\s2\s*quite\s*able$/)
  })

  it.each([
    ['one of its two accents', '\u1EBF', '\u00EA\u0301', 'ê'],
    ['its accent', 'é', 'e\u0301', 'e'],
    ['two accents', '\u1EBF', 'e\u0302\u0301', 'e'],
  ])('keep in the PDF what the font draws as a glyph of its own: %s', async (_, letter, drawn, plain) => {
    // no starter font lacks such a letter, so the glyphs of its parts stand for one sign here
    const parts = [...drawn].map((part) => fonts.shape(INTER(), part).gids[0]!)
    const run = (glyphs: GlyphRun['glyphs'], x: number): GlyphRun => ({ kind: 'glyphs', face: INTER(), size: 12000, color: { r: 0, g: 0, b: 0, a: 255 }, x, y: 50000, glyphs, text: '' })
    const pages = [{ width: 200000, height: 100000, items: [run(parts.map((gid, i) => ({ gid, dx: i * 6000, chars: i ? '' : letter })), 10000), run([{ gid: parts[0]!, dx: 0, chars: plain }], 90000)] }]
    expect((await pdfText(pages)).normalize('NFC').replace(/\s/g, '')).toBe(letter + plain)
  })

  it('leave the glyphs of other words as they were', () => {
    for (const glyph of runs(layOut('Grüße').list.pages).flatMap((r) => r.glyphs)) expect(Object.keys(glyph)).toEqual(['gid', 'dx', 'chars'])
  })
})
