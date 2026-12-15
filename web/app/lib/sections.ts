// The sections of a text (E9.12, D1980–D1983): what the outline panel lists, folds, filters and drags, and what the
// corkboard (E16.4) will show as cards. A section is a heading with everything after it up to the next heading of the
// same or a higher level, its lower headings included; the title starts none (the glossary's Section).
//
// Worked out here from the paragraphs the page holds, so the panel follows typing without asking; the server works out
// the same (`TextStructure.sections`) and is the one that says where a section may land (`move_section`, D1982). These
// sums only show it before anything is sent, as `objects-list.ts` does for a stack.

/** What a section needs of a paragraph. */
export interface SectionParagraph {
  id: string
  style: string
  text: string
}

/** One section: the id of its heading, the heading's level (1 or deeper), its last paragraph and the heading's words. */
export interface Section {
  heading: string
  level: number
  last: string
  text: string
}

/** One row of the outline panel: a section, how many sections deep it is (the tree), how far it is indented (its
 * heading level: a level change shows even where the nesting stays the same), how many headings it holds (all levels)
 * and whether those are folded away. */
export interface OutlineRow extends Section {
  depth: number
  indent: number
  inside: number
  folded: boolean
}

/** Where a dragged section may land: before each heading of `places`, `null` for the end of the text (D1982), in the
 * order of the text; `here` is where it stands now (a drop there changes nothing). */
export interface DropTargets {
  places: (string | null)[]
  here: string | null
}

/** The sections of `paragraphs` in the order of the text, a section before those inside it. `levelOf` gives a
 * style's heading level (0 the title), `null` for a paragraph that is no heading. */
export function sectionsOf(paragraphs: readonly SectionParagraph[], levelOf: (style: string) => number | null): Section[] {
  const found: Section[] = []
  const open: Section[] = []
  let previous: string | null = null
  for (const paragraph of paragraphs) {
    const level = levelOf(paragraph.style)
    if (level !== null) {
      while (open.length && open.at(-1)!.level >= level) open.pop()!.last = previous!
      if (level >= 1) {
        const section = { heading: paragraph.id, level, last: paragraph.id, text: paragraph.text }
        found.push(section)
        open.push(section)
      }
    }
    previous = paragraph.id
  }
  for (const section of open) section.last = previous!
  return found
}

/** The heading of the deepest section the paragraph `id` is in; `null` before the first heading or for no paragraph. */
export function sectionOf(sections: readonly Section[], paragraphs: readonly SectionParagraph[], id: string): string | null {
  const place = placesOf(paragraphs)
  const at = place.get(id)
  if (at === undefined) return null
  let found: string | null = null
  for (const section of sections) if (place.get(section.heading)! <= at && at <= place.get(section.last)!) found = section.heading
  return found
}

/** The rows the panel shows: every section, those inside a `folded` heading left out, or, with a `filter`, the
 * headings whose words hold it (any case) and the headings they are inside, whatever is folded. */
export function outlineRows(sections: readonly Section[], folded: ReadonlySet<string>, filter: string): OutlineRow[] {
  const outer = outerOf(sections)
  const wanted = filter.trim().toLocaleLowerCase()
  const shown = new Set<string>()
  if (wanted) {
    for (const [i, section] of sections.entries()) {
      if (!section.text.toLocaleLowerCase().includes(wanted)) continue
      for (let at: number | undefined = i; at !== undefined; at = outer[at]) shown.add(sections[at]!.heading)
    }
  }
  const insideCount = sections.map(() => 0)
  for (const i of sections.keys()) for (const a of chain(outer, i)) insideCount[a]!++
  const rows: OutlineRow[] = []
  for (const [i, section] of sections.entries()) {
    const ancestors = chain(outer, i)
    if (wanted ? !shown.has(section.heading) : ancestors.some((a) => folded.has(sections[a]!.heading))) continue
    const inside = insideCount[i]!
    const shut = !wanted && inside > 0 && folded.has(section.heading)
    rows.push({ ...section, depth: ancestors.length, indent: section.level - 1, inside, folded: shut })
  }
  return rows
}

/** Where the section of `heading` may be dropped (D1982): before every heading of its level or a higher one outside
 * it, and at the end. */
export function dropTargets(sections: readonly Section[], heading: string): DropTargets {
  const at = sections.findIndex((s) => s.heading === heading)
  if (at < 0) return { places: [], here: null }
  const level = sections[at]!.level
  const fits = (s: Section) => s.heading !== heading && s.level <= level
  const here = sections.slice(at + 1).find(fits)?.heading ?? null
  return { places: [...sections.filter(fits).map((s) => s.heading), null], here }
}

/** Where Alt+Shift+↓ (`1`) or ↑ (`-1`) moves the section of `heading`: the next place of `dropTargets` past where it
 * stands, `null` for the end of the text; `undefined` when it is at that end already. Down skips the place right after
 * the section, which is where it stands. */
export function stepTarget(sections: readonly Section[], heading: string, by: 1 | -1): string | null | undefined {
  const { places, here } = dropTargets(sections, heading)
  const at = places.indexOf(here)
  if (at < 0) return undefined
  const next = places[at + by]
  return next === undefined ? undefined : next
}

/** The style the heading of `heading` gets when it is promoted (`-1`) or demoted (`1`) one level (D1984): what
 * `styleFor` names for the new level (the built-in heading style of that level), `null` above level 1, where there is
 * no such style, or for a paragraph that starts no section. Only the heading changes; the ones under it keep theirs. */
export function levelStyle(
  sections: readonly Section[],
  heading: string,
  by: 1 | -1,
  styleFor: (level: number) => string | null,
): string | null {
  const section = sections.find((s) => s.heading === heading)
  if (!section || section.level + by < 1) return null
  return styleFor(section.level + by)
}

function placesOf(paragraphs: readonly SectionParagraph[]): Map<string, number> {
  return new Map(paragraphs.map((p, i) => [p.id, i]))
}

/** For each section, the index of the section right around it, `undefined` for one at the top. */
function outerOf(sections: readonly Section[]): (number | undefined)[] {
  const open: number[] = []
  return sections.map((section, i) => {
    while (open.length && sections[open.at(-1)!]!.level >= section.level) open.pop()
    const outer = open.at(-1)
    open.push(i)
    return outer
  })
}

/** The indexes of the sections around section `i`, the nearest first. */
function chain(outer: readonly (number | undefined)[], i: number): number[] {
  const found: number[] = []
  for (let at = outer[i]; at !== undefined; at = outer[at]) found.push(at)
  return found
}

/** Whether the outline's row of `heading`, its move or new level done (the server answered), takes the keyboard back:
 * only from nowhere (the page itself, after the rows were drawn again) or from itself. Anywhere else (the text, where
 * Enter put the caret meanwhile; another row; the filter) the keyboard stays where the person took it (UX-147).
 * `activeRow` is the heading of the row the keyboard is on, if it is on one. */
export function stepTakesKeysBack(active: unknown, body: unknown, activeRow: string | undefined, heading: string): boolean {
  return active === null || active === body || activeRow === heading
}
