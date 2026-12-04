/**
 * How far a turned object reaches (D1700): the box that holds a frame turned about its centre, in whole units, from
 * the table of sines of `./angles` (D910) and never from a floating-point sine. Print, the print preview and the editor
 * all measure a turned object with this; the server's `claudia_core.turning.turned_extent` gives the same numbers,
 * digit for digit (D1022).
 *
 * @module
 */
import { cosMillionths, sinMillionths } from './angles'
import type { Rect } from './list'

const MILLION = 1_000_000
const ceilDiv = (numerator: number, denominator: number): number => -Math.floor(-numerator / denominator)

/** The width and height of a `w` by `h` frame turned `rotation` whole degrees about its centre, rounded up so that the
 *  turned frame never reaches further than the numbers say. */
export function turnedExtent(w: number, h: number, rotation: number): { w: number; h: number } {
  const sine = Math.abs(sinMillionths(rotation))
  const cosine = Math.abs(cosMillionths(rotation))
  return { w: ceilDiv(w * cosine + h * sine, MILLION), h: ceilDiv(w * sine + h * cosine, MILLION) }
}

/** The box that holds `frame` turned `rotation` whole degrees about its centre: centred where the frame is and rounded
 *  outwards, so it holds all of the turned frame even when the centre lies between two units. */
export function turnedBounds(frame: Rect, rotation: number): Rect {
  const out = turnedExtent(frame.w, frame.h, rotation)
  const x = frame.x + Math.floor((frame.w - out.w) / 2)
  const y = frame.y + Math.floor((frame.h - out.h) / 2)
  return { x, y, w: frame.x + Math.ceil((frame.w + out.w) / 2) - x, h: frame.y + Math.ceil((frame.h + out.h) / 2) - y }
}
