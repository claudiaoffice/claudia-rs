// Which document the start page opens (E18.2): a claudia device names a document by an id nobody types, so the person
// chooses it from the list or types its name, which more than one document may have (D3097).
import { translate as t } from './i18n'

/** A document as the lists name it: `name` is missing on a server whose ids are the names people gave. */
export interface NamedDocument {
  id: string
  name?: string
}

/** What a list, the document field and the window call a document: its name, or its id when it has none. */
export function labelOf(document: NamedDocument): string {
  return document.name || document.id
}

/** The document that `typed`, the text of the document field, means: the one chosen from the list, while the field still
 *  says what it is called; else the one of that id; else the only one of that name. A text the list does not know is
 *  passed on as an id: the device may fetch that document from another one. */
export function documentToOpen(typed: string, chosen: string, documents: readonly NamedDocument[]): { id: string } | { error: string } {
  const text = typed.trim()
  const picked = documents.find((d) => d.id === chosen)
  if (picked && labelOf(picked) === text) return { id: picked.id }
  if (documents.some((d) => d.id === text)) return { id: text }
  const [named, another] = documents.filter((d) => d.name === text)
  if (named && another) return { error: t('More than one document is called “{name}”. Choose one from the list.', { name: text }) }
  return { id: named?.id ?? text }
}
