// Format ▸ Bulleted List, Numbered List, Continue List, Start Numbering At…, Indent and Outdent, Number Headings and
// All Numbering… (E9.22): the same entries in composes and creates, over the session's list requests. Each app says
// where its caret or selection is (`scheme`, `item`) and how it gives the keyboard back; a sheet has no lists.
import type { Translate } from './fits/conditions'
import type { Handlers } from './menus/assemble'
import { hasHeadingStyles, headingsNumbered, type ListInfo, type NumberedStyle, type NumberingHost, type SchemeInfo } from './numbering'

/** The largest first number a list may start at (the server's own limit). */
export const MAX_LIST_START = 999999

/** What the list entries need of the app they are in. */
export interface ListHost {
  t: Translate
  session: Pick<NumberingHost, 'newScheme' | 'changeScheme' | 'resetScheme' | 'removeScheme'> & {
    makeList(scheme: string | null): Promise<boolean>
    continueList(): Promise<boolean>
    canContinue(): boolean
    startAt(start: number): Promise<boolean>
    indent(by: 1 | -1): Promise<boolean>
    numberHeadings(on: boolean): Promise<boolean>
  }
  /** The document's books: its schemes, its lists and its styles. */
  books: { schemes: SchemeInfo[]; lists: ListInfo[]; styles: Record<string, NumberedStyle> }
  /** The scheme of the list at the caret or in the selection, if any. */
  scheme(): string | null
  /** The list item at the caret or in the selection, if any. */
  item(): { list: string } | null
  readonly(): boolean
  open(dialog: 'list-start' | 'numbering'): void
  close(): void
  /** Give the keyboard back to the text, where the app has one to give it to. */
  refocus?(): void
}

/** The first number a list may start at, from what was typed; `null` for anything else. */
export function parseListStart(value: string): number | null {
  const start = Number.parseInt(value, 10)
  return Number.isInteger(start) && start >= 1 && start <= MAX_LIST_START ? start : null
}

export function listFormatting(host: ListHost) {
  const { t, session } = host
  const styles = () => Object.values(host.books.styles)
  const kind = () => (['bullets', 'numbers'] as const).find((k) => k === host.scheme()) ?? null
  const makeList = (scheme: 'bullets' | 'numbers') => {
    void session.makeList(scheme)
    host.refocus?.()
  }

  /** What Start Numbering At… offers first: where the list at the caret starts now. */
  const listStart = () => String(host.books.lists.find((l) => l.id === host.item()?.list)?.start ?? 1)

  function startListAt(value: string) {
    const start = parseListStart(value)
    if (start === null) return
    void session.startAt(start)
    host.close()
    host.refocus?.()
  }

  /** What the numbering manager works with: the document's books, and the session's requests. */
  const numberingHost = (): NumberingHost => ({
    schemes: host.books.schemes,
    lists: host.books.lists,
    styles: styles(),
    readOnly: host.readonly(),
    newScheme: (like, name) => session.newScheme(like, name),
    changeScheme: (scheme) => session.changeScheme(scheme),
    resetScheme: (scheme) => session.resetScheme(scheme),
    removeScheme: (scheme) => session.removeScheme(scheme),
  })

  const handlers: Handlers = {
    'format.bulleted-list': { run: () => makeList('bullets'), checked: () => kind() === 'bullets' },
    'format.numbered-list': { run: () => makeList('numbers'), checked: () => kind() === 'numbers' },
    'format.list-continue': { run: () => void session.continueList(), notNow: () => (session.canContinue() ? null : t('There is no list before this one to go on from.')) },
    'format.list-start': { run: () => host.open('list-start') },
    'format.list-indent': { run: () => void session.indent(1) },
    'format.list-outdent': { run: () => void session.indent(-1) },
    'format.number-headings': {
      run: () => void session.numberHeadings(!headingsNumbered(styles())),
      checked: () => headingsNumbered(styles()),
      notNow: () => (hasHeadingStyles(styles()) ? null : t('No style gives a heading level here.')),
    },
    'format.all-numbering': { run: () => host.open('numbering') },
  }

  return { handlers, listStart, startListAt, numberingHost }
}
