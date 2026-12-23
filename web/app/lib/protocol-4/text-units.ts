// Counting text in the two units the window meets (D3123, Taiga #1055): the browser counts UTF-16 code units, protocol 4
// counts Unicode scalar values, as character ids do (a text chunk's character k is `[series, start + k]`). Conversions
// happen here, at the edge, and nowhere else. A caret moves by whole graphemes, so an emoji or a letter with its accent
// is stepped over at once.

/** The text's characters as protocol 4 counts them: one string per Unicode scalar value. */
export function scalarsOf(text: string): string[] {
  return Array.from(text)
}

/** How many characters protocol 4 counts in the text. */
export function scalarCount(text: string): number {
  let count = 0
  for (const _ of text) count++
  return count
}

/** How many scalar values come before the code unit offset `units`; an offset inside a surrogate pair counts as before
 *  its character, and one past the end as the end. */
export function scalarsBeforeUnit(text: string, units: number): number {
  let seen = 0
  let count = 0
  for (const scalar of text) {
    seen += scalar.length
    if (seen > units) break
    count++
  }
  return count
}

const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' })

/** The scalar offset of every grapheme boundary of the text, from 0 to its end. */
function boundaries(text: string): number[] {
  const found = [0]
  let count = 0
  for (const { segment } of graphemes.segment(text)) {
    count += scalarCount(segment)
    found.push(count)
  }
  return found
}

/** Where a caret at scalar offset `at` goes one grapheme back; it stays at the start. */
export function graphemeBefore(text: string, at: number): number {
  return boundaries(text).findLast((boundary) => boundary < at) ?? 0
}

/** Where a caret at scalar offset `at` goes one grapheme on; it stays at the end. */
export function graphemeAfter(text: string, at: number): number {
  const all = boundaries(text)
  return all.find((boundary) => boundary > at) ?? all.at(-1) ?? 0
}

/** Spaces and then a word, or a run of signs: what Ctrl+Delete takes. */
const WORD = /^\s*(?:[\p{L}\p{N}\p{M}_]+|[^\p{L}\p{N}\p{M}_\s]+)?/u
/** A word, or a run of signs, and the spaces after it at the end: what Ctrl+Backspace takes. */
const LAST_WORD = /(?:[\p{L}\p{N}\p{M}_]+|[^\p{L}\p{N}\p{M}_\s]+)?\s*$/u

/** Where a caret at scalar offset `at` goes one word back, never into a grapheme. */
export function wordBefore(text: string, at: number): number {
  const before = scalarsOf(text).slice(0, at).join('')
  const start = at - scalarCount(LAST_WORD.exec(before)?.[0] ?? '')
  return boundaries(text).findLast((boundary) => boundary <= start) ?? 0
}

/** Where a caret at scalar offset `at` goes one word on, never into a grapheme. */
export function wordAfter(text: string, at: number): number {
  const after = scalarsOf(text).slice(at).join('')
  const end = at + scalarCount(WORD.exec(after)?.[0] ?? '')
  return boundaries(text).find((boundary) => boundary >= end) ?? end
}

/** `text` cut into pieces of at most `max` characters, counted in scalar values. */
export function cutInto(text: string, max: number): string[] {
  const scalars = scalarsOf(text)
  const cut: string[] = []
  for (let at = 0; at < scalars.length; at += max) cut.push(scalars.slice(at, at + max).join(''))
  return cut
}
