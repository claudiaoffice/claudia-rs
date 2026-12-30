// What the object entries do, the same in the three apps (AR-20): Describe, Edit Text, the style, Rotate By, Delete and
// the clipboard of an object, and the workspace's entries around objects (Insert, Select Next Object, Reference, Styles
// and Colours, Authors). A workspace binds them to its canvas, grid or editor; an object's own menu binds the first
// group to the object under the pointer. Where an entry stands and when it fits is the definition's
// (`menus.generated.ts`); this only says what it does. The calls are `t('...')` on purpose, for
// `scripts/extract_i18n.py`.
import type { Translate } from '../fits/conditions'
import type { Handler, Handlers } from './assemble'
import { notYet } from './window-handlers'

/** The kinds of container Insert ▸ Container offers (D560); the server says which it makes (`containerTypes`). */
export const CONTAINER_KINDS = ['latex', 'mermaid', 'typst'] as const

/** The shapes Insert ▸ Shape offers; the server's library says which it has. */
export const SHAPE_KINDS = ['circle', 'rectangle', 'triangle'] as const

/** What an entry does: by itself, or with the workspace's own sentence for why it cannot run now. */
export type Doing = (() => void) | { run: () => void; notNow?: () => string | null }

/** What the object entries act on: the selection (a workspace's menus) or the object pressed (its own menu). */
export interface ObjectTarget {
  describe: Doing
  editText: Doing
  /** Format ▸ Apply Style… (`'apply'`) or Format ▸ Look… (no mode). */
  styleMenu: (mode?: 'apply') => void
  /** Why the object has no style to change now; `null` when it has. */
  styleNotNow?: () => string | null
  rotateBy: Doing
  remove: Doing
  /** The object's own Cut and Copy (its menu); a workspace's are the window's. With `picturesOnly`, the object's kind:
   * only a picture goes onto the clipboard there (D1229). */
  clip?: { cut: () => void; copy: () => void; picturesOnly?: () => string }
}

/** What the workspace's own object entries need of it. */
export interface ObjectWorkspace {
  /** Edit ▸ Reference: point at the thing in focus in the chat (E5.20). */
  reference: Doing
  /** Edit ▸ Go to Target: `here` says whether a reference is at hand. */
  goToTarget: { run: () => void; here: () => boolean }
  /** Edit ▸ Select Next / Previous Object (D1063). */
  step: (step: 1 | -1) => void
  insertImage: Doing
  insertTextBox: Doing
  /** Insert ▸ Container ▸ one of `CONTAINER_KINDS`. */
  insertContainer: (kind: string) => void
  /** Insert ▸ Shape ▸ one of `SHAPE_KINDS`: `library` holds the shapes there are, and `notNow` says why none can go in here. */
  shapes: { insert: (kind: string) => void; library: () => readonly { id: string }[]; notNow?: () => string | null }
  /** Format ▸ All Styles… and Format ▸ Colours…: the workspace's own dialogs. */
  dialog: (name: 'styles' | 'colours') => void
  /** View ▸ Authors, where the app tracks who wrote what; without, the entry is not here yet. */
  authors?: { on: () => boolean; toggle: () => void }
}

function handler(doing: Doing): Handler {
  return typeof doing === 'function' ? { run: doing } : doing
}

/** The entries that act on one object: for a workspace's menus, or for the object's own menu. */
export function objectHandlers(t: Translate, o: ObjectTarget): Handlers {
  const styleNotNow = o.styleNotNow
  return {
    'format.describe': handler(o.describe),
    'edit.edit-text': handler(o.editText),
    'format.apply-style': { run: () => o.styleMenu('apply'), notNow: styleNotNow },
    'format.look': { run: () => o.styleMenu(), notNow: styleNotNow },
    'format.rotate-by': handler(o.rotateBy),
    'edit.delete': handler(o.remove),
    ...(o.clip ? clipHandlers(t, o.clip) : {}),
  }
}

function clipHandlers(t: Translate, clip: NonNullable<ObjectTarget['clip']>): Handlers {
  const notNow = () => (!clip.picturesOnly || clip.picturesOnly() === 'image' ? null : t('Only a picture can be cut or copied.'))
  return { 'edit.cut': { run: clip.cut, notNow }, 'edit.copy': { run: clip.copy, notNow } }
}

function shapeHandler(t: Translate, kind: string, { insert, library, notNow }: ObjectWorkspace['shapes']): Handler {
  const missing = () => (library().some((shape) => shape.id === kind) ? null : t('This server offers no such shape.'))
  return { run: () => insert(kind), notNow: () => notNow?.() ?? missing() }
}

/** All the object entries of a workspace's menus: those of the selection, and the workspace's own. */
export function workspaceObjectHandlers(t: Translate, selection: ObjectTarget, w: ObjectWorkspace): Handlers {
  return {
    ...objectHandlers(t, selection),
    'edit.reference': handler(w.reference),
    'edit.go-to-target': { run: w.goToTarget.run, notNow: () => (w.goToTarget.here() ? null : t('There is no reference here.')) },
    'edit.select-next-object': { run: () => w.step(1) },
    'edit.select-previous-object': { run: () => w.step(-1) },
    'edit.image': handler(w.insertImage),
    'edit.text-box': handler(w.insertTextBox),
    ...Object.fromEntries(CONTAINER_KINDS.map((kind) => [`insert.container.${kind}`, { run: () => w.insertContainer(kind) }])),
    ...Object.fromEntries(SHAPE_KINDS.map((kind) => [`insert.shape.${kind}`, shapeHandler(t, kind, w.shapes)])),
    'format.all-styles': { run: () => w.dialog('styles') },
    'format.colours': { run: () => w.dialog('colours') },
    'view.authors': w.authors ? { run: w.authors.toggle, checked: w.authors.on } : notYet(t),
  }
}
