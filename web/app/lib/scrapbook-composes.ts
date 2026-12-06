// What the scrapbook needs of a text (E16.7, D1108): a note is pinned to a paragraph and, if any, the words selected in
// it; a pin is alive while the paragraph is there and still has those words; Go selects them again.
import { translate as t } from './i18n'
import type { ScrapbookHost, ScrapbookPin } from './scrapbook'
import type { TextSession } from './text-session'

/** The longest quote a pin keeps (D1920). */
export const MAX_QUOTE = 300

/** What the host needs of the text editor on the page. */
export interface ComposesEditor {
  /** The page's selection into the session first: a key acts where the caret is now. */
  syncCaret: () => void
  scrollToParagraph: (id: string) => void
  focus: () => void
}

/** The words of a selection that a pin keeps: those in its first paragraph, at most MAX_QUOTE characters; `null` for a
 * caret. */
export function quoteOf(text: string, start: number, end: number): string | null {
  const words = text.slice(start, end).trim()
  if (!words) return null
  return words.length <= MAX_QUOTE ? words : words.slice(0, MAX_QUOTE).trimEnd()
}

export function composesScrapbookHost(session: TextSession, editor: ComposesEditor): ScrapbookHost {
  const state = session.state
  const paragraph = (id: string) => state.paragraphs.find((p) => p.id === id)
  return {
    selection(): ScrapbookPin | null {
      editor.syncCaret()
      const range = session.range()
      if (!range || session.isCollapsed()) return null
      const [from, to] = range
      const text = paragraph(from.paragraph)?.text ?? ''
      const end = to.paragraph === from.paragraph ? to.offset : text.length
      const quote = quoteOf(text, from.offset, end)
      return quote === null ? null : { element: from.paragraph, quote }
    },
    alive(pin) {
      const found = paragraph(pin.element)
      return !!found && (pin.quote === null || found.text.includes(pin.quote))
    },
    label(pin) {
      const index = state.paragraphs.findIndex((p) => p.id === pin.element)
      const name = session.nameOf(pin.element) || (index >= 0 ? t('Paragraph {n}', { n: index + 1 }) : pin.element)
      return pin.quote ? `${name} · “${pin.quote}”` : name
    },
    goTo(pin) {
      const found = paragraph(pin.element)
      if (!found) return
      const at = pin.quote ? Math.max(0, found.text.indexOf(pin.quote)) : 0
      const length = pin.quote && found.text.includes(pin.quote) ? pin.quote.length : 0
      session.setSelection({ paragraph: pin.element, offset: at }, { paragraph: pin.element, offset: at + length })
      editor.scrollToParagraph(pin.element)
      editor.focus()
    },
    async share() {
      session.notice(t('Sharing is not here yet in this app.'), 'warning')
      return false
    },
  }
}
