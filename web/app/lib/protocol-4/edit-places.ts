// Keeping a composes window's places right (Taiga #1055): the caret, the selection's other end and the places of edits
// not answered yet, as the text changes under them. Someone else deletes a character a place is after (D3131); an
// edit is answered and its characters get ids (D3120). Every function here is pure.
import type { CharId, NamedEvent, ReplaceText } from '../protocol-4.generated'
import { isUnanswered, type DrawnId, type UnansweredEdit, type WindowAnchor } from './drawn-text'
import { scalarsOf } from './text-units'
import { indexOfId, OutOfStep, renamedId, type WindowCharacter } from './window-text'

/** Where a place goes when one change turned the window text `before` into `after`: a character that went is replaced
 *  by the nearest one before it that stays, or the head. The window holds no tombstones, so it cannot stay after the
 *  gone one as a text anchor would (D3123); D3131 says why that is enough. */
export function placeAfterChange(before: readonly WindowCharacter[], after: readonly WindowCharacter[], anchor: WindowAnchor): WindowAnchor {
  if (anchor === null || isUnanswered(anchor) || indexOfId(after, anchor) >= 0) return anchor
  const at = indexOfId(before, anchor)
  for (let i = at - 1; i >= 0; i--) {
    const id = before[i]?.id
    if (id && indexOfId(after, id) >= 0) return id
  }
  return null
}

/** What stays of a removal not answered yet when one change turned `before` into `after`: its first and last
 *  characters that are still there, or null when none is. */
export function removeAfterChange(
  before: readonly WindowCharacter[],
  after: readonly WindowCharacter[],
  remove: { from: DrawnId; to: DrawnId },
): { from: DrawnId; to: DrawnId } | null {
  if (isUnanswered(remove.from) || isUnanswered(remove.to)) return remove
  const from = indexOfId(before, remove.from)
  const to = indexOfId(before, remove.to)
  const kept = before.slice(from, to + 1).filter((c) => indexOfId(after, c.id) >= 0)
  const first = kept[0]
  const last = kept.at(-1)
  return first && last ? { from: first.id, to: last.id } : null
}

/** The ids of the characters an answered edit put in, matched by its answer (D3120): its cursor is the last of them, so
 *  they are the `text`'s length of characters ending there. Null when they are not there, or are not what it typed:
 *  the window is then out of step. */
export function answeredIds(windowCharacters: readonly WindowCharacter[], cursor: CharId | null, text: string): CharId[] | null {
  const typed = scalarsOf(text)
  if (typed.length === 0) return []
  if (cursor === null) return null
  const last = indexOfId(windowCharacters, cursor)
  const first = last - typed.length + 1
  if (last < 0 || first < 0) return null
  const found = windowCharacters.slice(first, last + 1)
  return found.every((c, k) => c.ch === typed[k]) ? found.map((c) => c.id) : null
}

/** `anchor`, with the characters of the answered edit `seq` named by the ids it got. */
export function withAnswered(anchor: WindowAnchor, seq: number, ids: readonly CharId[]): WindowAnchor {
  if (anchor === null || !isUnanswered(anchor) || anchor.edit !== seq) return anchor
  return ids[anchor.k] ?? anchor
}

/** `edit` with every place it names passed through `place`. */
export function editWithPlaces(edit: UnansweredEdit, place: (anchor: WindowAnchor) => WindowAnchor): UnansweredEdit {
  const remove = edit.remove && { from: place(edit.remove.from) ?? edit.remove.from, to: place(edit.remove.to) ?? edit.remove.to }
  return { ...edit, after: place(edit.after), remove }
}

/** Whether `anchor` names a character of one of the edits `seqs`. */
export function namesEditOf(anchor: WindowAnchor, seqs: ReadonlySet<number>): boolean {
  return anchor !== null && isUnanswered(anchor) && seqs.has(anchor.edit)
}

/** `edit` as protocol 4's `replace_text`; null when it names a character with no id. */
export function wireEdit(edit: UnansweredEdit): ReplaceText | null {
  const { after, remove } = edit
  if (after !== null && isUnanswered(after)) return null
  if (!remove) return { after, text: edit.text }
  const { from, to } = remove
  if (isUnanswered(from) || isUnanswered(to)) return null
  return { after, remove: { from, to }, text: edit.text }
}

/** `id` renamed by `named`, or itself when `named` does not name it. */
export function renamedChar(id: CharId, named: NamedEvent): CharId {
  try {
    return renamedId(id, named)
  } catch (error) {
    if (error instanceof OutOfStep) return id // a provisional id `named` does not name: it falls back to where it was drawn
    throw error
  }
}

/** `anchor` renamed by `named`: an unanswered character and the head stay as they are. */
export function renamedAnchor(anchor: WindowAnchor, named: NamedEvent): WindowAnchor {
  return anchor === null || isUnanswered(anchor) ? anchor : renamedChar(anchor, named)
}
