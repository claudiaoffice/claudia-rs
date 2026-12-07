// The bibliography of a composes text (E9.15, D2183): the entries the server keeps as BibTeX, and the line a list of
// them shows for each (the mock-up `notes/mockups/bib-2-panel-composes.svg`: "Victor, Geels & Sharpe · 2019").
import { translate as t } from './i18n'
import type { Result } from './protocol'

/** One entry, as the server's `bibliography` answers it and its `bibliography` event carries it (D2161: declared on the
 *  server): `key`, `type` (lower case), `authors` (family names; the editors' when it names no author), `more_authors`
 *  (the list ends in `and others`), `year`, `title`, and `text`, the entry exactly as it was given. */
export type BibliographyEntry = Result<'bibliography'>['entries'][number]

/** Who wrote it: one name, two joined by "&", three as "A, B & C", more (or `and others`) as "A et al.". */
export function authorLine(entry: Pick<BibliographyEntry, 'authors' | 'more_authors'>): string {
  const names = entry.authors
  if (names.length === 0) return ''
  if (names.length > 3 || entry.more_authors) return t('{name} et al.', { name: names[0]! })
  if (names.length === 1) return names[0]!
  return t('{names} & {last}', { names: names.slice(0, -1).join(', '), last: names.at(-1)! })
}

/** The line that names the entry in a list: who and when, "Victor, Geels & Sharpe · 2019"; its key when it names
 *  neither. */
export function entryLine(entry: BibliographyEntry): string {
  const parts = [authorLine(entry), entry.year].filter((part) => part !== '')
  return parts.length > 0 ? parts.join(' · ') : entry.key
}
