// A cell whose text is the name of a style offers to apply it, first in its menu (E6.33 slice C, D1887). The server
// decides when it is chosen (`apply_named_style`, `WorkbookModel.style_named_at`); this says the same of the styles
// and the cell the page has, so that the menu can show the entry, with the style's name in it, at once.
import type { Content } from './cells'

/** What of a style the rule reads. */
export interface NamedStyle {
  id: string
  name: string
  origin?: 'builtin' | 'template'
  hidden?: boolean
  kind: string
}

/** A name as style names are compared: case and extra spaces do not count (`StyleBook.name_taken`). */
function folded(name: string): string {
  return name.split(/\s+/).filter(Boolean).join(' ').toLowerCase()
}

/** The kinds of style a slot of a cell takes: a paragraph style both, a box style the box (D305, D316); never an outline. */
const CELL_KINDS = new Set(['paragraph', 'box'])

/** The style the text of `cell` names, when the menu offers to apply it: not a built-in or hidden style, nor one of a
 * kind no slot of a cell takes, nor `has`, the style the cell's box has already. `null` for any other cell. */
export function styleNamedBy<S extends NamedStyle>(cell: Content, styles: Record<string, S>, has: string): S | null {
  if (cell?.t !== 'text' || typeof cell.v !== 'string' || !cell.v.trim()) return null
  const wanted = folded(cell.v)
  const found = Object.values(styles).find((style) => folded(style.name) === wanted)
  if (!found || found.origin === 'builtin' || found.hidden || !CELL_KINDS.has(found.kind) || found.id === has) return null
  return found
}
