// The server's own name (D1060): an administrator gives it in Server settings ▸ Access & documents. A document's
// history names the server by it, and says "this server" while it has none: never a name made from an account (D151),
// the way the page's label of a server is (D168).
import { translate as t } from './i18n'

/** What Server settings says while the server has no name of its own; `null` once it has one. */
export function nameNotice(name: string | null): string | null {
  return name === null ? t('This server has no name yet. A document’s history calls it “this server” until an administrator names it.') : null
}
