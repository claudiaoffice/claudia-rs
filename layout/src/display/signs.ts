/**
 * Signs that a font does not have (D3291). Shaping gives them the font's glyph 0, which says nothing about what is
 * missing. Here each becomes a drawn box, so that the preview, whose browser would take the sign from another font, and
 * the PDF show the same, and a note names it. This works on the finished pages, and so for every app that has any.
 *
 * @module
 */
import type { Note } from '../apps/objects'
import type { FontSet } from '../fonts/fontset'
import { mulDivRound } from '../units'
import { type DisplayItem, type DisplayPage, type GlyphRun, type PathItem, rectPath, type RunGlyph } from './list'

/** How many signs a note names; it counts the others. */
export const NAMED_SIGNS = 20

/** The glyph every font has for what it lacks. */
const NOT_THERE = 0

/** One sign of a run: the glyphs that draw it. HarfBuzz keeps an emoji of several characters, a flag or a letter with
 *  its accents together, so this is what a person sees as one. */
interface DrawnSign {
  glyphs: RunGlyph[]
  text: string
  missing: boolean
}

function signsOf(run: GlyphRun): DrawnSign[] {
  const signs: DrawnSign[] = []
  for (const glyph of run.glyphs) {
    if (glyph.chars !== '' || !signs.length) signs.push({ glyphs: [], text: glyph.chars, missing: false })
    const sign = signs.at(-1)!
    sign.glyphs.push(glyph)
    if (glyph.gid === NOT_THERE) sign.missing = true
  }
  return signs
}

/** The box in the place of a missing sign that reaches from `left` to `right` (from the run's `x`). */
function boxFor(fonts: FontSet, run: GlyphRun, left: number, right: number): PathItem {
  const { capHeight, ascender, unitsPerEm } = fonts.metrics(run.face)
  const line = Math.max(1, Math.round(run.size / 20))
  const height = mulDivRound(capHeight || ascender, run.size, unitsPerEm)
  const outer = { x: run.x + left + line, y: run.y - height, w: Math.max(Math.round(run.size / 3), right - left - 2 * line), h: height }
  // the line is drawn inside the box
  const half = Math.floor(line / 2)
  return { kind: 'path', ops: rectPath({ x: outer.x + half, y: outer.y + half, w: outer.w - line, h: outer.h - line }), fill: null, stroke: run.color, lineWidth: line }
}

/** `run` with a box for every missing sign and a run of its own for the letters before, between and after them. */
function withBoxes(fonts: FontSet, run: GlyphRun, found: Set<string>): DisplayItem[] {
  const signs = signsOf(run)
  const { advances, unitsPerEm } = fonts.info(run.face.sha256)
  const last = run.glyphs.at(-1)!
  const end = last.dx + mulDivRound(advances[last.gid] ?? 0, run.size, unitsPerEm)
  // glyphs stand as they are drawn: in a word that runs from right to left, the last one is read first
  const backwards = run.text !== signs.map((sign) => sign.text).join('')
  const asRead = <T>(list: readonly T[]): T[] => (backwards ? [...list].reverse() : [...list])

  for (const sign of asRead(signs)) if (sign.missing) found.add(sign.text)
  const items: DisplayItem[] = []
  let kept: DrawnSign[] = []
  const keep = () => {
    const from = kept[0]?.glyphs[0]!.dx ?? 0
    const glyphs = kept.flatMap((sign) => sign.glyphs).map((glyph) => ({ ...glyph, dx: glyph.dx - from }))
    if (glyphs.length) items.push({ ...run, x: run.x + from, glyphs, text: asRead(kept).map((sign) => sign.text).join('') })
    kept = []
  }
  signs.forEach((sign, i) => {
    if (!sign.missing) return void kept.push(sign)
    keep()
    items.push(boxFor(fonts, run, sign.glyphs[0]!.dx, signs[i + 1]?.glyphs[0]!.dx ?? end))
  })
  keep()
  return items
}

function drawn(fonts: FontSet, items: readonly DisplayItem[], found: Set<string>): DisplayItem[] {
  return items.flatMap((item): DisplayItem[] => {
    if (item.kind === 'group') return [{ ...item, items: drawn(fonts, item.items, found) }]
    if (item.kind === 'glyphs' && item.glyphs.some((glyph) => glyph.gid === NOT_THERE)) return withBoxes(fonts, item, found)
    return [item]
  })
}

/** Draw a box for every sign on `pages` that its font does not have. The note that names them, or none. */
export function drawMissingSigns(fonts: FontSet, pages: readonly DisplayPage[]): Note[] {
  const found = new Set<string>()
  for (const page of pages) page.items = drawn(fonts, page.items, found)
  if (!found.size) return []
  const signs = [...found].slice(0, NAMED_SIGNS).join(' ')
  const more = found.size - NAMED_SIGNS
  return more > 0
    ? [{ kind: 'signs', reason: 'the font has no letters for {signs} and {more} more', values: { signs, more } }]
    : [{ kind: 'signs', reason: 'the font has no letters for {signs}', values: { signs } }]
}
