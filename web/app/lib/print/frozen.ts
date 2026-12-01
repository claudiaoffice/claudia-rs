// A print preview shows the document as it was when it was opened (UX-103, D1761): another person's change does not
// reach the pages, and what is printed is what is shown. Here is what every print source needs for that: a copy no later
// change reaches, and whether someone else has moved the document since.

/** Where the document stood when the preview opened. */
export interface Mark {
  revision: string | null
  seen: ReadonlySet<string>
}

/** What a session's state says about the steps of the history (`BaseState`). */
interface Steps {
  revision: string | null
  entries: readonly { revision: string; author: string | null }[]
  me: { user: string }
}

/** Where the document stands now: its revision and the steps this person has been told of. */
export function markOf(state: Steps): Mark {
  return { revision: state.revision, seen: new Set(state.entries.map((entry) => entry.revision)) }
}

/** Whether someone else changed the document since `mark`. Her own steps (the page setup and the language, all she can
 *  change while the preview is open, D1762) are not a move. A viewer is told no steps (D1261), and cannot change
 *  how the document prints: for her, any new revision is someone else's. */
export function movedSince(state: Steps, mark: Mark): boolean {
  if (state.revision === mark.revision) return false
  const newer = state.entries.filter((entry) => !mark.seen.has(entry.revision))
  return newer.length === 0 || newer.some((entry) => entry.author !== state.me.user)
}

/** A copy of what the server sent (plain data), which no later change of the session's state reaches. */
export function copyOf<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}
