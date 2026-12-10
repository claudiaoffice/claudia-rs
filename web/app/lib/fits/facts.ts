// What is true now, for judging whether a menu entry fits (D1601): who you are, what the server, the client and the
// ai can do, what the document has, and what is selected. Plain data, gathered by the window and its workspace.

/** Why an entry does not fit, in the order a notice names them (D1642): who you are matters more than what is selected,
 * and the print preview, which holds whoever you are, comes first (D1760). */
export const REASONS = ['preview', 'role', 'server', 'client', 'ai', 'document', 'selection'] as const
export type Reason = (typeof REASONS)[number]

/** One selected thing. A caret in text is a thing (`range: false`), so that text entries fit it, but not "something".
 * The words of a selected text box or shape are text too (`holdsText`), and a list's item where `listItem` says so. An
 * object lies at the `front` of its stack when nothing lies in front of it, at the `back` when nothing lies behind it
 * (E10.33); an app that has no Arrange does not say. A `group` is an object group (D1746). Cells pressed for their menu
 * say whether their text `namesStyle` the menu offers to apply (D1927). A `free` object is a text box or picture of a
 * layout that is not a placeholder yet (E10.27). */
export type Thing =
  | { kind: 'text'; range: boolean; listItem: boolean }
  | { kind: 'cells'; namesStyle?: boolean }
  | { kind: 'table-cells'; count: number; merged: boolean }
  | { kind: 'object'; holdsText: boolean; canTurn: boolean; onGrid: boolean; listItem?: boolean; front?: boolean; back?: boolean; group?: boolean; free?: boolean }

export interface Facts {
  role: 'owner' | 'editor' | 'viewer'
  client: 'web' | 'desktop'
  /** The ai can really answer: a model is set up, not the scripted stand-in (D1615). */
  ai: boolean
  /** The tools of the server that draw containers: `latex`, `mermaid`, `typst`. */
  tools: ReadonlySet<string>
  document: {
    undo: boolean
    redo: boolean
    /** Something a cross reference can point at. */
    references: boolean
    randomNumbers: boolean
    /** A place a reference in the chat took you from, to go back to (View ▸ Back Where I Was). */
    backPlace: boolean
    slides: number
    /** The place of the slide shown among the slides, from 0; -1 when none is shown (Move Slide, D2202). */
    slideHere: number
    /** Objects where I am: on the slide shown (D1745). */
    objectsHere: number
  }
  /** Everything selected; several things fit only when each fits (D1601). */
  selection: readonly Thing[]
  /** The print preview is open in this window: only what is marked for it fits (D1760). */
  previewing: boolean
}
