// What the scrapbook needs of a text (E16.7, D1108): a note is pinned to a paragraph and, if any, the words selected in
// it; a pin is alive while the paragraph is there and still has those words; Go selects them again.
import { translate as t } from './i18n'
import type { PictureImport } from './images'
import { naturalSizeOf, pictureUrl, type ScrapbookHost, type ScrapbookPin } from './scrapbook'
import type { ComposesWindowSession } from './window-session'

/** The longest quote a pin keeps (D2121). */
export const MAX_QUOTE = 300

/** What the host needs of the text editor on the page. */
export interface ComposesEditor {
  /** The page's selection into the session first: a key acts where the caret is now. */
  syncCaret: () => void
  scrollToParagraph: (id: string) => void
  focus: () => void
  /** Edit ▸ Image…'s way: a picture hanging from the caret, at its own proportions (`TextWorkspace.addPicture`). */
  insertPicture: (picture: PictureImport, aspect: number) => Promise<string | null>
}

/** The words of a selection that a pin keeps: those in its first paragraph, at most MAX_QUOTE characters; `null` for a
 * caret. */
export function quoteOf(text: string, start: number, end: number): string | null {
  const words = text.slice(start, end).trim()
  if (!words) return null
  return words.length <= MAX_QUOTE ? words : words.slice(0, MAX_QUOTE).trimEnd()
}

export function composesScrapbookHost(session: ComposesWindowSession, editor: ComposesEditor): ScrapbookHost {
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
    /** A copy where the caret is, as her own edit (D2124): the text as plain text, as a paste does, then the picture
     * hanging from where the text ends, as Edit ▸ Image… does. Nothing in it names the note. */
    async share({ text, picture }) {
      if (!state.selection || session.readOnly) {
        session.notice(t('Put the cursor into a text first.'), 'warning')
        return false
      }
      // a copy goes in beside what is selected, never over it
      const range = session.range()
      if (range && !session.isCollapsed()) session.setSelection(range[1])
      if (text.trim()) {
        session.paste(text)
        await session.flush()
      }
      if (picture) {
        const natural = await naturalSizeOf(pictureUrl(picture))
        const alt = text.trim().slice(0, 120)
        const copy: PictureImport = { data: picture, alt, sourceName: 'scrapbook', sourcePath: null, ...(natural ? { natural } : {}) }
        const aspect = natural ? natural.width / natural.height : 4 / 3
        if (!(await editor.insertPicture(copy, aspect))) return false
      }
      return true
    },
  }
}
