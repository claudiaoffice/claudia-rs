// What a key does to a composes window's text (D3120, D3121, Taiga #1055): each key becomes an edit not answered yet,
// protocol 4's `replace_text` with places in the drawn text, and where the caret goes. Every function here is pure;
// `text-view.ts` queues, sends and draws what they make.
import type { CharRange } from '../protocol-4.generated'
import { anchorIndex, isUnanswered, sameDrawnId, type DrawnCharacter, type DrawnId, type UnansweredEdit, type WindowAnchor } from './drawn-text'
import { graphemeAfter, graphemeBefore, scalarCount, scalarsOf } from './text-units'
import { PARAGRAPH_BREAK } from './window-text'

/** The caret and the other end of the selection; the selection is empty when both are the same place. */
export interface Selection {
  caret: WindowAnchor
  mark: WindowAnchor
}

/** An edit a key made, where the caret goes, and whether the window tells the device where its caret is once the edit
 *  is answered (`look`, after Enter at a paragraph's start: Q8). */
export interface Made {
  edit: UnansweredEdit
  caret: WindowAnchor
  look: boolean
}

/** `text` typed at the caret, or over the selection. */
export function typing(drawn: readonly DrawnCharacter[], selection: Selection, seq: number, text: string): Made {
  const edit = { ...replacing(drawn, selection), seq, text }
  return { edit, caret: lastTyped(edit), look: false }
}

/** Enter: a paragraph break after the caret, or over the selection. At a paragraph's very start the new break goes
 *  before the paragraph's break, at the head of the text for the first paragraph, and the caret stays where it is, so
 *  the text keeps its paragraph (D3121, D3122). */
export function enter(drawn: readonly DrawnCharacter[], selection: Selection, seq: number): Made {
  const at = anchorIndex(drawn, selection.caret)
  if (!isEmpty(selection) || drawn[at - 1]?.ch !== PARAGRAPH_BREAK) return typing(drawn, selection, seq, PARAGRAPH_BREAK)
  const edit = { seq, after: drawn[at - 2]?.id ?? null, remove: null, text: PARAGRAPH_BREAK }
  return { edit, caret: selection.caret, look: true }
}

/** Backspace: the selection, or the grapheme before the caret, or at a paragraph's start its break, which joins it to
 *  the paragraph above. Nothing at the start of the first paragraph (D3073). */
export function backspace(drawn: readonly DrawnCharacter[], selection: Selection, seq: number): Made | null {
  if (!isEmpty(selection)) return typing(drawn, selection, seq, '')
  const at = anchorIndex(drawn, selection.caret)
  if (at <= 1) return null
  const from = drawn[at - 1]?.ch === PARAGRAPH_BREAK ? at - 1 : graphemeStep(drawn, at, -1)
  return removal(drawn, seq, from, at)
}

/** Delete: the selection, or the grapheme after the caret, or at a paragraph's end the next one's break. Nothing at the
 *  end of the text. */
export function deleteForward(drawn: readonly DrawnCharacter[], selection: Selection, seq: number): Made | null {
  if (!isEmpty(selection)) return typing(drawn, selection, seq, '')
  const at = anchorIndex(drawn, selection.caret)
  if (at >= drawn.length) return null
  const to = drawn[at]?.ch === PARAGRAPH_BREAK ? at + 1 : graphemeStep(drawn, at, 1)
  return removal(drawn, seq, at, to)
}

/** Where a caret at index `at` of the drawn text goes one step back or on: by grapheme in a paragraph, over a break
 *  between two, and never before the first break, where nothing can be typed. */
export function caretStep(drawn: readonly DrawnCharacter[], at: number, direction: -1 | 1): number {
  if (direction < 0) {
    if (at <= 1) return Math.min(at, drawn.length)
    return drawn[at - 1]?.ch === PARAGRAPH_BREAK ? at - 1 : graphemeStep(drawn, at, -1)
  }
  if (at >= drawn.length) return at
  return drawn[at]?.ch === PARAGRAPH_BREAK ? at + 1 : graphemeStep(drawn, at, 1)
}

/** `next` joined into `last`, the edit before it that has not gone yet: typing at its end added, Backspace at its end
 *  taken off, typing put in where a removal removed. `edit` is null when nothing is left of it; `anchor` turns places
 *  that named `next`'s characters into `last`'s. Null when they do not join: a paragraph break is never joined to text,
 *  and no request carries more than `maxText` characters. */
export function mergedInto(
  last: UnansweredEdit,
  next: UnansweredEdit,
  maxText: number,
): { edit: UnansweredEdit | null; anchor: (anchor: WindowAnchor) => WindowAnchor } | null {
  if (last.text.includes(PARAGRAPH_BREAK) || next.text.includes(PARAGRAPH_BREAK)) return null
  const length = scalarCount(last.text)
  const end = length > 0 ? { edit: last.seq, k: length - 1 } : last.after
  if (next.remove === null && sameDrawnId(next.after, end)) {
    if (length + scalarCount(next.text) > maxText) return null
    const moved = (anchor: WindowAnchor) => (anchor !== null && isUnanswered(anchor) && anchor.edit === next.seq ? { edit: last.seq, k: anchor.k + length } : anchor)
    return { edit: { ...last, text: last.text + next.text }, anchor: moved }
  }
  const kept = trimmedFrom(last, next, length)
  if (kept === null) return null
  const text = scalarsOf(last.text).slice(0, kept).join('')
  return { edit: text === '' && last.remove === null ? null : { ...last, text }, anchor: (anchor) => anchor }
}

/** Whether `edit` touches words someone holds: a character it removes, or the character it puts text after. A lock on
 *  characters the window does not draw cannot be told, so it refuses nothing (the device then refuses, `locked`). */
export function touchesLock(drawn: readonly DrawnCharacter[], edit: UnansweredEdit, locks: readonly CharRange[]): boolean {
  const touched: [number, number][] = []
  if (edit.remove) touched.push([anchorIndex(drawn, edit.remove.from) - 1, anchorIndex(drawn, edit.remove.to) - 1])
  if (edit.text !== '' && edit.after !== null) {
    const after = anchorIndex(drawn, edit.after) - 1
    touched.push([after, after])
  }
  return locks.some((lock) => {
    const from = anchorIndex(drawn, lock.from) - 1
    const to = anchorIndex(drawn, lock.to) - 1
    if (from < 0 || to < 0) return false
    return touched.some(([first, last]) => first >= 0 && first <= to && last >= from)
  })
}

/** How many of `last`'s characters stay when `next` is Backspace over the end of them; null when it is not. */
function trimmedFrom(last: UnansweredEdit, next: UnansweredEdit, length: number): number | null {
  const remove = next.remove
  if (next.text !== '' || remove === null || !isUnanswered(remove.from) || !isUnanswered(remove.to)) return null
  if (remove.from.edit !== last.seq || remove.to.edit !== last.seq || remove.to.k !== length - 1) return null
  const kept = remove.from.k
  const before = kept > 0 ? { edit: last.seq, k: kept - 1 } : last.after
  return sameDrawnId(next.after, before) ? kept : null
}

function isEmpty(selection: Selection): boolean {
  return sameDrawnId(selection.caret, selection.mark)
}

/** The places of an edit that replaces the selection: after the character before it, removing what it covers. */
function replacing(drawn: readonly DrawnCharacter[], selection: Selection): Pick<UnansweredEdit, 'after' | 'remove'> {
  const caret = anchorIndex(drawn, selection.caret)
  const mark = anchorIndex(drawn, selection.mark)
  const from = Math.min(caret, mark)
  const to = Math.max(caret, mark)
  const after = drawn[from - 1]?.id ?? null
  if (from === to) return { after: selection.caret, remove: null }
  return { after, remove: { from: idAt(drawn, from), to: idAt(drawn, to - 1) } }
}

/** The edit removing the characters from index `from` to before `to`, the caret going where they were. */
function removal(drawn: readonly DrawnCharacter[], seq: number, from: number, to: number): Made {
  const after = drawn[from - 1]?.id ?? null
  return { edit: { seq, after, remove: { from: idAt(drawn, from), to: idAt(drawn, to - 1) }, text: '' }, caret: after, look: false }
}

function lastTyped(edit: UnansweredEdit): WindowAnchor {
  const length = scalarCount(edit.text)
  return length > 0 ? { edit: edit.seq, k: length - 1 } : edit.after
}

/** The index one grapheme back or on from `at`, inside the paragraph that holds it. */
function graphemeStep(drawn: readonly DrawnCharacter[], at: number, direction: -1 | 1): number {
  let start = at
  while (start > 0 && drawn[start - 1]?.ch !== PARAGRAPH_BREAK) start--
  let end = at
  while (end < drawn.length && drawn[end]?.ch !== PARAGRAPH_BREAK) end++
  const text = drawn
    .slice(start, end)
    .map((c) => c.ch)
    .join('')
  const offset = at - start
  return start + (direction < 0 ? graphemeBefore(text, offset) : graphemeAfter(text, offset))
}

function idAt(drawn: readonly DrawnCharacter[], index: number): DrawnId {
  const c = drawn[index]
  if (!c) throw new RangeError(`no character at ${index}`)
  return c.id
}
