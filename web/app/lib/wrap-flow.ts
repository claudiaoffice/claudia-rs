// How the browser's own lines are made to go round an object (CODE-64, D1068). The layout engine does this for the
// printed pages and the print preview (D1062); the flowing editor is the browser's, so it is told with CSS floats: an
// invisible box, as wide as the room the object takes from the lines, in the paragraph where that room starts (D1705).
//
// The room is the band print keeps free (`bandOf` of the layout library, D1703) round the box that holds the object
// turned (D1704). The box floats from the top of its paragraph and is shaped (`shape-outside`) so that only the band
// takes room: the lines above it stay where they are. A float can only take room from one side of a line, from the
// edge of the paragraph to the object: the words the engine sets *beside* the object on the far side are not set there
// by the browser (the printed page shows them). That is the browser's limit, said here, not hidden.
import { bandOf, turnedBounds, type Wrap } from '@claudia/layout'
import { keptAcross } from './text-object-layer'

/** A rectangle, in the coordinates of the page the editor is shown on. */
export interface Rect {
  left: number
  top: number
  width: number
  height: number
}

/** The room an object takes from the lines of the paragraph its band starts in, as a CSS float. */
export interface WrapFloat {
  /** The side of the paragraph the box floats to. */
  side: 'left' | 'right'
  /** How far it reaches in from that side (`px`). */
  width: number
  /** How tall the band is (`px`). */
  height: number
  /** How far below the top of the paragraph the band begins (`px`, never negative: a float cannot rise above its
   * paragraph, so a band that starts above the first paragraph is cut there). */
  top: number
}

/** The modes that take room from the lines. */
export const takesRoom = (wrap: Wrap): boolean => wrap === 'around' || wrap === 'above-below'

/**
 * The frame of an object `w` by `h`, turned `rotation` degrees, anchored at `spot` and moved by `away`, kept inside the
 * text `column` across (the box that holds it turned does not stick out, as in print): where the object is drawn
 * (`floatBox` of text-object-layer.ts, in page coordinates).
 */
export function objectRect(spot: { left: number; top: number }, away: { dx?: number; dy?: number }, w: number, h: number, column?: Rect, rotation = 0): Rect {
  return { left: keptAcross(spot.left + (away.dx ?? 0), w, h, rotation, column), top: spot.top + (away.dy ?? 0), width: w, height: h }
}

/** The box that holds a frame turned `rotation` degrees (D1700). */
export function heldBox(frame: Rect, rotation: number): Rect {
  const b = turnedBounds({ x: frame.left, y: frame.top, w: frame.width, h: frame.height }, rotation)
  return { left: b.x, top: b.y, width: b.w, height: b.h }
}

/**
 * The float that makes the lines of a paragraph (content box `paragraph`) keep out of the band print keeps free round
 * `box` (`bandOf`, D1703), or `null` for a mode that takes no room or a band that ends above the paragraph. *Above and
 * below* takes the whole width, so that the words stop above and go on below; *around* takes the side the object is
 * nearer to, from the paragraph's edge to the band's far side.
 */
export function floatFor(wrap: Wrap, gap: number, box: Rect, paragraph: Pick<Rect, 'left' | 'top' | 'width'>): WrapFloat | null {
  const band = bandOf({ box: { x: box.left, y: box.top, w: box.width, h: box.height }, wrap, gap }, { left: paragraph.left, right: paragraph.left + paragraph.width })
  if (!band) return null
  const top = Math.max(0, band.y - paragraph.top)
  const height = band.y + band.h - paragraph.top - top
  if (height <= 0) return null
  if (wrap === 'above-below') return { side: 'left', width: paragraph.width, height, top }
  const nearer = box.left + box.width / 2 < paragraph.left + paragraph.width / 2 ? 'left' : 'right'
  const width = nearer === 'left' ? band.x + band.w - paragraph.left : paragraph.left + paragraph.width - band.x
  return { side: nearer, width, height, top }
}

/** The style of the box a float is drawn with: from the top of its paragraph, its area (`shape-outside`) starting where
 * the band does, so the lines above the band are not pushed down (D1705). */
export function floatStyle(f: WrapFloat | undefined): Record<string, string> {
  if (!f) return { display: 'none' }
  return { float: f.side, width: `${f.width}px`, height: `${f.top + f.height}px`, shapeOutside: `inset(${f.top}px 0px 0px 0px)` }
}

/** An object the words go round, with what decides how: where it hangs, how it is moved off there, how large it is
 * and how far it is turned. */
export interface Hung {
  id: string
  paragraph: string
  offset: number
  wrap: Wrap
  gap: number
  dx?: number
  dy?: number
  w: number
  h: number
  rotation: number
}

/** What measuring needs of the page: the browser's in the editor, an invented one in the tests. */
export interface WrapPage {
  /** Take every float out of the lines. */
  clear(): void
  /** The top-left corner of the text, as the lines are now: the page can shift under a measurement (taking the floats
   * out shortens it, and the browser keeps the view where it was), so each place is measured from here, at the same
   * moment, and kept from here, not from the screen. */
  origin(): { left: number; top: number }
  /** The text column objects are kept inside across, as the lines are now. */
  column(): Rect
  /** The top-left corner of the character an object hangs from, as the lines are now. */
  spotOf(paragraph: string, offset: number): { left: number; top: number } | null
  /** The content box of a paragraph, as the lines are now. */
  paragraphOf(paragraph: string): Pick<Rect, 'left' | 'top' | 'width'> | null
  /** The paragraph a band that starts at height `top` starts in: the last that starts at or above it, else the first. */
  hostOf(top: number): string | null
  /** Put the float of `id` into the lines of paragraph `host` (`null`: it takes no room); what was put, as the page
   * made it (a float that meets one put before is moved down by the browser, and shortened from the top to match). */
  put(id: string, f: WrapFloat | null, host: string): WrapFloat | null
}

/** The floats of `hung` (in the order of the text), the paragraph each is put in, and the place each object hangs at,
 * from the top left of the text (`WrapPage.origin`). Each is measured with the floats before it in the lines and its
 * own out of them, so that no object is measured against its own box, and the same text always gives the same boxes. */
export function measureFloats(
  hung: readonly Hung[],
  page: WrapPage,
): { floats: Record<string, WrapFloat>; hosts: Record<string, string>; spots: Map<string, { left: number; top: number }> } {
  const floats: Record<string, WrapFloat> = {}
  const hosts: Record<string, string> = {}
  const spots = new Map<string, { left: number; top: number }>()
  page.clear()
  for (const h of hung) {
    // all of it read at the same moment: the lines do not change between the reads
    const origin = page.origin()
    const spot = page.spotOf(h.paragraph, h.offset)
    if (!spot) continue
    spots.set(`${h.paragraph}:${h.offset}`, { left: spot.left - origin.left, top: spot.top - origin.top })
    const box = heldBox(objectRect(spot, h, h.w, h.h, page.column(), h.rotation), h.rotation)
    const host = (takesRoom(h.wrap) ? page.hostOf(box.top - h.gap) : null) ?? h.paragraph
    const paragraph = page.paragraphOf(host)
    if (!paragraph) continue
    hosts[h.id] = host
    const f = page.put(h.id, floatFor(h.wrap, h.gap, box, paragraph), host)
    if (f) floats[h.id] = f
  }
  return { floats, hosts, spots }
}
