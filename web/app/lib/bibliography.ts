// The bibliography of a composes text (E9.15, D2183, D2185): the entries the server keeps as BibTeX, each with its
// id, its name (worked out from the entry until somebody chooses one) and its citation key.
import type { Result } from './protocol'

/** One entry, as the server's `bibliography` answers it and its `bibliography` event carries it (D2161: declared on the
 *  server): `id`, `name` and `named` (a person chose the name), `key`, `type` (lower case), `authors` (family names;
 *  the editors' when it names no author), `more_authors` (the list ends in `and others`), `year`, `title`, and `text`,
 *  the entry exactly as it was given. */
export type BibliographyEntry = Result<'bibliography'>['entries'][number]

/** How a word is compared in a search: without case and accents, so "godel" finds Gödel. */
const folded = (words: string): string => words.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** The entries a search for `query` finds, in the order of the bibliography: those whose name, title, citation key,
 *  authors or year hold every word of it. An empty search finds them all. */
export function findEntries(entries: readonly BibliographyEntry[], query: string): BibliographyEntry[] {
  const words = folded(query).split(/\s+/).filter(Boolean)
  if (!words.length) return [...entries]
  return entries.filter((entry) => {
    const said = folded([entry.name, entry.title, entry.key, entry.year, ...entry.authors].join(' '))
    return words.every((word) => said.includes(word))
  })
}
