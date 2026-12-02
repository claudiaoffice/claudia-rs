// Performance guards: generous limits, so a slow CI machine passes but an accidental quadratic step does not.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeAll, describe, expect, it } from 'vitest'
import { layoutText, type TextObject } from '../src/apps/composes'
import type { FontSet } from '../src/fonts/fontset'
import type { FontResolver } from '../src/fonts/resolve'
import { flowItems, paginate } from '../src/flow/paginate'
import { contentBox, pageGeometry, paperById } from '../src/flow/paper'
import { writePdf } from '../src/pdf/writer'
import { blocks, sampleParagraphs } from './sample'
import { here } from './helpers'
import { world } from './world'
import { hyphenatorFor } from './fonts'

let fonts: FontSet
let resolver: FontResolver
beforeAll(async () => ({ fonts, resolver } = await world()))

describe('performance', () => {
  it('lays out, paginates and writes about 100 A4 pages in a few seconds', () => {
    const a4 = paperById('a4')!
    const g = pageGeometry(a4.width, a4.height, 'portrait', { top: 70866, right: 70866, bottom: 70866, left: 70866 })
    const paras = sampleParagraphs(700)
    const t0 = performance.now()
    // justified body text, hyphenated by the German patterns: the whole of what a page costs
    const bs = blocks(fonts, resolver, paras, contentBox(g).w, { hyphenator: hyphenatorFor('de') })
    const pages = paginate(bs, g)
    const display = flowItems(fonts, pages, bs, g)
    const t1 = performance.now()
    const pdf = writePdf(display, fonts, () => undefined, { title: 'perf' })
    const t2 = performance.now()
    const hyphenated = bs.reduce((n, b) => n + b.layout.lines.filter((l) => l.hyphenated).length, 0)
    expect(hyphenated).toBeGreaterThan(50)
    console.log(`${pages.length} pages (${hyphenated} hyphenated lines): layout ${Math.round(t1 - t0)} ms, PDF ${Math.round(t2 - t1)} ms, ${Math.round(pdf.length / 1024)} KB`)
    expect(pages.length).toBeGreaterThan(80)
    expect(t1 - t0).toBeLessThan(4000)
    expect(t2 - t1).toBeLessThan(6000)
  })

  it('places 40 objects the words give way to in a text of about 75 pages in a few seconds (D1703)', () => {
    // each object is placed with the ones before it in place, so the text is settled once per object; the paragraphs
    // no new object reaches are laid out once and kept
    const styles = JSON.parse(readFileSync(join(here, 'composes-styles.json'), 'utf8'))
    const paragraphs = sampleParagraphs(400).map((p, i) => ({ id: `b${i}`, style: 'body', text: p.text }))
    const objects = Array.from({ length: 40 }, (_, k) => ({
      id: `o${k}`, kind: 'text', w: 150, h: 90, style: 'plain-box', paragraph: null, ref: null, rotation: 30,
      anchor: { kind: 'paragraph', holder: `b${k * 10}`, offset: 0, dx: (k % 3) * 120, dy: 0, wrap: k % 2 ? 'around' : 'above-below', gap: 8 },
    })) as TextObject[]
    const page = { paper: 'a4', width: 595276, height: 841890, orientation: 'portrait' as const, margins: [70866, 70866, 70866, 70866] as [number, number, number, number], page_numbers: false }
    const t0 = performance.now()
    const out = layoutText({ paragraphs, styles, page, language: 'de', objects }, fonts, resolver, { hyphenator: hyphenatorFor('de') })
    const took = performance.now() - t0
    console.log(`${out.list.pages.length} pages, 40 objects: ${Math.round(took)} ms`)
    expect(out.list.pages.length).toBeGreaterThan(60)
    expect(took).toBeLessThan(8000)
  })
})
