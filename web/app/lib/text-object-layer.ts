// Where an object hangs in the text, on the screen (D560, D1023): at the character it is anchored to, moved by the
// offset the model keeps (`dx`, `dy`), floating over the words without pushing any aside (D179). That is the rule the
// printed page follows (`layoutText`, D907), so what is seen here is what is printed, up to the small differences
// between the browser's lines and the layout engine's. Pure arithmetic over rectangles, so it can be tested.
import { turnedBounds } from '@claudia/layout'

export interface Box {
  left: number
  top: number
  width: number
  height: number
}

/** A point on the screen: the top-left corner of the anchor character. */
export interface Spot {
  left: number
  top: number
}

/** How far an object is moved off its anchor, as the model keeps it. */
export interface Away {
  dx?: number
  dy?: number
}

/**
 * The left edge of the frame of an object `w` by `h`, turned `rotation` degrees, that would start at `left`: moved so
 * that the box that holds it turned (D1700) lies inside the text `column` across, as print keeps it inside the page's
 * margins (D1704), the left edge winning when the box is wider than the column.
 */
export function keptAcross(left: number, w: number, h: number, rotation: number, column?: Pick<Box, 'left' | 'width'>): number {
  if (!column) return left
  const held = turnedBounds({ x: left, y: 0, w, h }, rotation)
  return left + Math.max(column.left, Math.min(held.x, column.left + column.width - held.w)) - held.x
}

/**
 * The box of an object `w` by `h`, turned `rotation` degrees, anchored at `spot` and moved by `away`, in the
 * coordinates of the layer `layer` is the box of: its frame, unturned. It is kept inside the text `column` across
 * (`keptAcross`), and the box that holds it turned is never put above the layer's top.
 */
export function floatBox(layer: Box, spot: Spot, away: Away, w: number, h: number, column?: Box, rotation = 0): Box {
  const left = keptAcross(spot.left + (away.dx ?? 0), w, h, rotation, column)
  const top = spot.top + (away.dy ?? 0) - layer.top
  const above = turnedBounds({ x: 0, y: top, w, h }, rotation).y // where the box that holds it starts
  return { left: left - layer.left, top: top - Math.min(0, above), width: w, height: h }
}

/** The text column of a box whose words are inset by `left` and `right` (its padding): where an object may hang. */
export function columnOf(box: Box, left: number, right: number): Box {
  return { left: box.left + left, top: box.top, width: Math.max(0, box.width - left - right), height: box.height }
}

/**
 * Whether a press at `target` should let go of the selected object: any press that is not on an object (or on its
 * grip, which is inside it). Takes anything with a `closest`, so that it can be tested without a DOM.
 */
export function letsGoOfObject(target: { closest?: (selector: string) => unknown } | null): boolean {
  return !target?.closest?.('[data-object]')
}

/** The paragraph to hang from after a step with the arrow keys: the next or the previous, staying at the ends. */
export function neighbour(paragraphs: readonly string[], current: string, step: 1 | -1): string {
  const at = paragraphs.indexOf(current)
  if (at < 0) return current
  return paragraphs[Math.min(paragraphs.length - 1, Math.max(0, at + step))]!
}
