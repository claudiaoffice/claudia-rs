import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeAll, describe, expect, it } from 'vitest'
import { layoutText, type TextDocument, type TextObject, type TextStyle } from '../src/apps/composes'
import { walk, type DisplayItem, type GlyphRun, type Rect } from '../src/display/list'
import type { FontSet } from '../src/fonts/fontset'
import type { FontResolver } from '../src/fonts/resolve'
import { canonicalJson } from '../src/canonical'
import { turnedBounds } from '../src/display/turning'
import { hyphenatorFor } from './fonts'
import { here } from './helpers'
import { world } from './world'

let fonts: FontSet
let resolver: FontResolver
beforeAll(async () => ({ fonts, resolver } = await world()))

const STYLES: TextStyle[] = JSON.parse(readFileSync(join(here, 'composes-styles.json'), 'utf8'))
const A4 = { paper: 'a4', width: 595276, height: 841890, orientation: 'portrait' as const, margins: [70866, 70866, 70866, 70866] as [number, number, number, number], page_numbers: false }
const GERMAN = { hyphenator: hyphenatorFor('de') }
const SENTENCE = 'Eine Seite ist in Claudia keine Vermutung des Browsers mehr, sondern das Ergebnis einer Rechnung, die auf jedem Rechner dieselben Zahlen liefert. '
const para = (n: number) => SENTENCE.repeat(n).trim()

type Wrap = 'over' | 'around' | 'above-below' | 'behind'
function picture(wrap: Wrap | undefined, extra: object = {}): TextObject {
  return {
    id: 'o1', kind: 'text', w: 200, h: 150, style: 'plain-box', paragraph: { style: 'body', text: 'Bild' }, ref: null, rotation: 0,
    anchor: { kind: 'paragraph', holder: 'b1', offset: 0, dx: 200, dy: 0, ...(wrap ? { wrap, gap: 8 } : {}), ...extra },
  } as TextObject
}

function doc(objects: TextObject[], paragraphs = 3): TextDocument {
  return {
    paragraphs: Array.from({ length: paragraphs }, (_, i) => ({ id: `b${i + 1}`, style: 'body', text: para(6) })),
    styles: STYLES, page: A4, language: 'de', objects,
  }
}

const runsOf = (items: DisplayItem[]): GlyphRun[] => [...walk(items)].filter((r): r is GlyphRun => r.kind === 'glyphs')
/** the text runs of a page that are not inside an object, and the object's rectangle */
function split(items: DisplayItem[]): { text: GlyphRun[]; object: Rect | null } {
  const group = items.find((i) => i.kind === 'group')
  const inside = new Set(group && group.kind === 'group' ? runsOf(group.items) : [])
  return { text: runsOf(items.filter((i) => i.kind !== 'group')).filter((r) => !inside.has(r)), object: group && group.kind === 'group' ? group.clip : null }
}
const right = (r: GlyphRun) => r.x + (r.glyphs.at(-1)?.dx ?? 0) // the left edge of the run's last glyph: a lower bound for its end
const MPT8 = 8 * 750

describe('text flowing around a floating object (D1061)', () => {
  it('is the layout it was without a wrap when the wrap is "over the text" or none is saved', () => {
    const plain = layoutText(doc([picture(undefined)]), fonts, resolver, GERMAN)
    const over = layoutText(doc([picture('over')]), fonts, resolver, GERMAN)
    expect(canonicalJson(over.list)).toBe(canonicalJson(plain.list))
  })

  it('keeps every word of "around" text clear of the object and its gap, with text on both sides of it', () => {
    const out = layoutText(doc([picture('around')]), fonts, resolver, GERMAN)
    const { text, object } = split(out.list.pages[0]!.items)
    expect(object).not.toBeNull()
    const o = object!
    const beside = text.filter((r) => r.y > o.y && r.y - 1 < o.y + o.h + MPT8)
    expect(beside.length).toBeGreaterThan(4)
    for (const r of beside) expect(r.x >= o.x + o.w + MPT8 || right(r) <= o.x - MPT8).toBe(true)
    expect(beside.some((r) => r.x < o.x)).toBe(true)
    expect(beside.some((r) => r.x >= o.x + o.w)).toBe(true)
  })

  it('loses no word and keeps their order when it wraps', () => {
    const plain = layoutText(doc([]), fonts, resolver, GERMAN)
    const wrapped = layoutText(doc([picture('around')]), fonts, resolver, GERMAN)
    const words = (pages: typeof plain.list.pages) => pages.flatMap((p) => split(p.items).text).map((r) => r.text).join(' ').replace(/\s+/g, ' ').replace(/- /g, '')
    expect(words(wrapped.list.pages).length).toBeGreaterThan(0)
    const flat = (s: string) => s.replace(/[\s-]/g, '')
    expect(flat(words(wrapped.list.pages))).toBe(flat(words(plain.list.pages)))
  })

  it('leaves the object where the layout without the wrap puts it, at its anchor line', () => {
    const plain = layoutText(doc([picture('over')]), fonts, resolver, GERMAN)
    const wrapped = layoutText(doc([picture('around')]), fonts, resolver, GERMAN)
    expect(split(wrapped.list.pages[0]!.items).object).toEqual(split(plain.list.pages[0]!.items).object)
  })

  it('stops the text above an "above and below" object and goes on below it, none beside it', () => {
    const out = layoutText(doc([picture('above-below', { dy: 60 })]), fonts, resolver, GERMAN)
    const { text, object } = split(out.list.pages[0]!.items)
    const o = object!
    const top = o.y - MPT8
    const bottom = o.y + o.h + MPT8
    expect(text.filter((r) => r.y > top + 12000 && r.y < bottom)).toEqual([]) // no baseline inside the band
    expect(text.some((r) => r.y <= top + 12000)).toBe(true)
    expect(text.some((r) => r.y >= bottom)).toBe(true)
  })

  it('pushes the whole paragraph below an object that hangs at its first line when it is "above and below"', () => {
    const out = layoutText(doc([picture('above-below')]), fonts, resolver, GERMAN)
    const { text, object } = split(out.list.pages[0]!.items)
    const o = object!
    expect(Math.min(...text.map((r) => r.y))).toBeGreaterThanOrEqual(o.y + o.h + MPT8)
  })

  it('draws a "behind" object before the text and lets the text run through it as before', () => {
    const plain = layoutText(doc([]), fonts, resolver, GERMAN)
    const behind = layoutText(doc([picture('behind')]), fonts, resolver, GERMAN)
    const items = behind.list.pages[0]!.items
    expect(items[0]!.kind).toBe('group')
    expect(canonicalJson(items.slice(1))).toBe(canonicalJson(plain.list.pages[0]!.items))
  })

  it('lets the later pages carry what the wrapped page could not hold, and never loses a paragraph', () => {
    const many = doc([picture('around')], 14)
    const out = layoutText(many, fonts, resolver, GERMAN)
    expect(out.notes).toEqual([])
    expect(out.list.pages.length).toBeGreaterThanOrEqual(layoutText(doc([], 14), fonts, resolver, GERMAN).list.pages.length)
    expect(out.pageOf.size).toBe(14)
  })

  it('gives the same list every time', () => {
    const a = layoutText(doc([picture('around')]), fonts, resolver, GERMAN)
    const b = layoutText(doc([picture('around')]), fonts, resolver, GERMAN)
    expect(canonicalJson(a.list)).toBe(canonicalJson(b.list))
  })

  it('wraps round two objects, one in each paragraph, without a line on either', () => {
    const second = { ...picture('around'), id: 'o2', anchor: { kind: 'paragraph', holder: 'b2', offset: 0, dx: 0, dy: 0, wrap: 'around', gap: 8 } } as TextObject
    const out = layoutText(doc([picture('around'), second]), fonts, resolver, GERMAN)
    for (const page of out.list.pages) {
      const groups = page.items.filter((i) => i.kind === 'group')
      const rects = groups.map((g) => (g.kind === 'group' ? g.clip! : null)).filter((r): r is Rect => r !== null)
      for (const r of runsOf(page.items.filter((i) => i.kind !== 'group'))) {
        for (const o of rects) {
          const inBand = r.y > o.y && r.y < o.y + o.h + 1
          expect(inBand && right(r) > o.x && r.x < o.x + o.w).toBe(false)
        }
      }
    }
  })
  it('places each object where the text with the objects before it puts its character, as the editor does (CODE-116, D1703)', () => {
    // a box taller than a paragraph in each of the paragraphs 2 to 5, at their start, the words going above and below:
    // each paragraph goes on below the box before, so each box stands below the one before it, never in one heap after
    // the first paragraph
    const boxes = [2, 3, 4, 5].map((n) => ({ ...picture('above-below'), id: `o${n}`, w: 180, h: 120, anchor: { kind: 'paragraph', holder: `b${n}`, offset: 0, dx: 0, dy: 0, wrap: 'above-below', gap: 8 } }) as TextObject)
    const out = layoutText({ ...doc(boxes, 6), paragraphs: Array.from({ length: 6 }, (_, i) => ({ id: `b${i + 1}`, style: 'body', text: para(1) })) }, fonts, resolver, GERMAN)
    expect(out.notes).toEqual([])
    const rects = out.list.pages[0]!.items.flatMap((i) => (i.kind === 'group' && i.clip ? [i.clip] : []))
    expect(rects).toHaveLength(4)
    for (let k = 1; k < rects.length; k++) expect(rects[k]!.y).toBeGreaterThanOrEqual(rects[k - 1]!.y + rects[k - 1]!.h + MPT8)
    // and no word between two of them: the words of paragraph n are below box n
    const text = split(out.list.pages[0]!.items).text
    for (const o of rects) expect(text.filter((r) => r.y > o.y - MPT8 && r.y - 1 < o.y + o.h + MPT8)).toEqual([])
  })

  describe('a turned object (UX-51, D1226, D1704)', () => {
    /** A picture 200 by 100 in the second paragraph, turned, the words going `wrap`; the box that holds it on the page. */
    const turned = (wrap: Wrap, rotation: number, anchor: object = {}, w = 200, h = 100) => {
      const o = { ...picture(wrap), id: 'p', kind: 'image', paragraph: null, ref: null, w, h, rotation, anchor: { kind: 'paragraph', holder: 'b2', offset: 0, dx: 150, dy: 0, wrap, gap: 8, ...anchor } } as TextObject
      const out = layoutText(doc([o], 4), fonts, resolver, GERMAN)
      const group = out.list.pages[0]!.items.find((i) => i.kind === 'group')
      if (!group || group.kind !== 'group') throw new Error('the picture is not drawn')
      return { out, frame: group.clip!, box: turnedBounds(group.clip!, rotation), text: runsOf(out.list.pages[0]!.items.filter((i) => i.kind !== 'group')) }
    }
    for (const rotation of [45, 90]) {
      it(`keeps every word of "around" text clear of the box that holds it at ${rotation}°`, () => {
        const { box, text } = turned('around', rotation)
        const beside = text.filter((r) => r.y > box.y - MPT8 && r.y - 1 < box.y + box.h + MPT8)
        expect(beside.length).toBeGreaterThan(2)
        for (const r of beside) expect(r.x >= box.x + box.w + MPT8 - 1 || right(r) <= box.x - MPT8 + 1).toBe(true)
      })
      it(`lets no line of "above and below" text into the box that holds it at ${rotation}°`, () => {
        const { box, text } = turned('above-below', rotation)
        expect(text.filter((r) => r.y > box.y - MPT8 && r.y - 1 < box.y + box.h + MPT8)).toEqual([])
      })
    }
    it('draws it from its frame, turned about the frame’s centre', () => {
      const { out, frame } = turned('around', 90)
      const group = out.list.pages[0]!.items.find((i) => i.kind === 'group')!
      expect(group.kind === 'group' && [group.rotation, group.origin]).toEqual([90, { x: frame.x + frame.w / 2, y: frame.y + frame.h / 2 }])
      expect([frame.w, frame.h]).toEqual([150000, 75000])
    })
    it('reaches above the paragraph it hangs from, and the words there give way too (D1228)', () => {
      // 300 × 100 turned a quarter in the third paragraph: its box starts 100 px above the paragraph's first line
      const o = { ...picture('above-below'), id: 'p', kind: 'image', paragraph: null, ref: null, w: 300, h: 100, rotation: 90, anchor: { kind: 'paragraph', holder: 'b3', offset: 0, dx: 150, dy: 0, wrap: 'above-below', gap: 8 } } as TextObject
      const out = layoutText({ ...doc([o], 4), paragraphs: Array.from({ length: 4 }, (_, i) => ({ id: `b${i + 1}`, style: 'body', text: para(2) })) }, fonts, resolver, GERMAN)
      const group = out.list.pages[0]!.items.find((i) => i.kind === 'group')
      if (!group || group.kind !== 'group') throw new Error('the picture is not drawn')
      const box = turnedBounds(group.clip!, 90)
      const plain = layoutText({ ...doc([], 4), paragraphs: Array.from({ length: 4 }, (_, i) => ({ id: `b${i + 1}`, style: 'body', text: para(2) })) }, fonts, resolver, GERMAN)
      const third = Math.min(...runsOf(plain.list.pages[0]!.items).filter((r) => r.text.length > 0).map((r) => r.y).filter((y) => y > box.y + 100 * 750))
      expect(box.y).toBeLessThan(third - 75000) // above the third paragraph's first line
      const text = runsOf(out.list.pages[0]!.items.filter((i) => i.kind !== 'group'))
      expect(text.filter((r) => r.y > box.y - MPT8 && r.y - 1 < box.y + box.h + MPT8)).toEqual([])
      expect(text.some((r) => r.y <= box.y - MPT8)).toBe(true) // the second paragraph's first lines stay above it
    })
    it('keeps the box that holds it inside the margins across', () => {
      const { box } = turned('around', 45, { dx: 2000 })
      expect(box.x + box.w).toBe(A4.width - A4.margins[1])
    })
  })

  it('puts a paragraph on the next page when an object leaves it no room on this one, and settles', () => {
    // the box above the third paragraph pushes it down, and the turned picture of the fourth reaches up over it: the
    // third paragraph has no room left on the first page, so it starts on the second, below nothing
    const at = (id: string, holder: string, w: number, h: number, rotation: number) =>
      ({ ...picture('above-below'), id, w, h, rotation, anchor: { kind: 'paragraph', holder, offset: 0, dx: 0, dy: 0, wrap: 'above-below', gap: 8 } }) as TextObject
    const names = ['Alpha', 'Bravo', 'Charlie', 'Delta', 'Echo', 'Foxtrot']
    const text = { ...doc([at('t', 'b1', 240, 120, 30), at('r', 'b3', 160, 160, 0), at('p', 'b4', 300, 100, 90)], 6), paragraphs: names.map((n, i) => ({ id: `b${i + 1}`, style: 'body', text: Array(30).fill(n).join(' ') })) }
    const out = layoutText(text, fonts, resolver, GERMAN)
    expect(out.notes).toEqual([])
    for (const page of out.list.pages) {
      const boxes = page.items.flatMap((i) => (i.kind === 'group' && i.clip ? [turnedBounds(i.clip, i.rotation)] : []))
      for (const r of runsOf(page.items.filter((i) => i.kind !== 'group'))) for (const o of boxes) expect(r.y > o.y && r.y - 1 < o.y + o.h + MPT8).toBe(false)
    }
    expect(out.pageOf.get('b3')).toBe(2)
  })

  it('settles with several objects of every kind over many pages, and puts no word inside any of them', () => {
    const at = (id: string, paragraph: string, wrap: Wrap, dx: number, dy: number, w = 180, h = 120): TextObject =>
      ({ ...picture(wrap), id, w, h, anchor: { kind: 'paragraph', holder: paragraph, offset: 0, dx, dy, wrap, gap: 8 } }) as TextObject
    const objects = [at('a', 'b2', 'around', 0, 20), at('b', 'b5', 'above-below', 100, 0, 300, 90), at('c', 'b9', 'around', 330, 10), at('d', 'b12', 'around', 150, 40, 120, 200)]
    const out = layoutText(doc(objects, 18), fonts, resolver, GERMAN)
    expect(out.notes).toEqual([])
    for (const page of out.list.pages) {
      const rects = page.items.flatMap((i) => (i.kind === 'group' && i.clip ? [i.clip] : []))
      const text = runsOf(page.items.filter((i) => i.kind !== 'group'))
      for (const o of rects) for (const r of text) expect(r.y > o.y && r.y < o.y + o.h + 1 && right(r) > o.x && r.x < o.x + o.w).toBe(false)
    }
    expect(out.pageOf.size).toBe(18)
  })
})
