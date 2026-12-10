// Dragging a slide tab along the row (E10.1, D2222): where the mark between two tabs is, and where the slide goes.

/** The gap a pointer at `x` over a tab that spans `left` to `left + width` stands for: before the tab (`index`) in its
 *  left half, after it (`index + 1`) in its right half. Gaps are numbered from 0 (before the first tab). */
export function gapAt(x: number, left: number, width: number, index: number): number {
  return x < left + width / 2 ? index : index + 1
}

/** The place, from 0, a slide at `from` takes when it is dropped into `gap`; `null` when it lands where it is (the gap
 *  just before or just after it). The slide's own place is taken out first, so a gap after it is one place less. */
export function dropPlace(from: number, gap: number): number | null {
  if (gap === from || gap === from + 1) return null
  return gap > from ? gap - 1 : gap
}
