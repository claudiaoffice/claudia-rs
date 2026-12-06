// What the scrapbook needs of a workbook (E16.7, D1108): a note is pinned to a range of a sheet, written as the sheet's
// id and the range in A1 form (`s1!D2:D9`), so a renamed sheet keeps its pins; or, with a slide on show, to that slide
// (E6.31). A pin is alive while its sheet or slide is there. Sharing puts the text in from the selected cell, as a paste
// does, and the picture there, as Insert ▸ Image does (D2124).
import { columnIndex, columnName } from './cells'
import { translate as t } from './i18n'
import type { PictureImport } from './images'
import { naturalSizeOf, pictureUrl, type ScrapbookHost, type ScrapbookPin } from './scrapbook'
import type { Session } from './session'

/** A range of a sheet, its corners included, rows and columns counted from 0. */
export interface SheetRange {
  sheet: string
  r0: number
  c0: number
  r1: number
  c1: number
}

const cell = (row: number, col: number) => `${columnName(col)}${row + 1}`

/** `s1!D2:D9`, or `s1!B3` for one cell. */
export function rangeElement(range: SheetRange): string {
  const one = range.r0 === range.r1 && range.c0 === range.c1
  return `${range.sheet}!${cell(range.r0, range.c0)}${one ? '' : `:${cell(range.r1, range.c1)}`}`
}

/** The range a pin's element names; `null` for anything else (a slide). */
export function rangeOf(element: string): SheetRange | null {
  const at = element.lastIndexOf('!')
  if (at <= 0) return null
  const m = /^([A-Z]{1,3})([1-9]\d*)(?::([A-Z]{1,3})([1-9]\d*))?$/.exec(element.slice(at + 1))
  if (!m) return null
  const [r0, c0] = [Number(m[2]) - 1, columnIndex(m[1]!)]
  const [r1, c1] = m[3] ? [Number(m[4]) - 1, columnIndex(m[3])] : [r0, c0]
  return { sheet: element.slice(0, at), r0, c0, r1, c1 }
}

/** What the host needs of the workbook on the page. */
export interface SheetsWorkbook {
  /** The cells selected on the sheet on show. */
  selected: () => { r0: number; c0: number; r1: number; c1: number }
  /** Show the sheet and select the range. */
  select: (range: SheetRange) => Promise<void>
  /** Show a slide (E6.31). */
  showSlide: (id: string) => Promise<void>
  /** Words into the cells from the selected one on, a line to a row and a tab to a column, as a paste does. */
  paste: (rows: string[][]) => Promise<void>
  /** Insert ▸ Image's way: the picture at the selected cell, or on the slide on show. */
  insertPicture: (picture: PictureImport, aspect: number) => Promise<string | null>
}

export function sheetsScrapbookHost(session: Session, book: SheetsWorkbook): ScrapbookHost {
  const state = session.state
  const sheetName = (id: string) => state.sheets.find((s) => s.id === id)?.name
  return {
    selection(): ScrapbookPin | null {
      if (state.activeSlide) return { element: state.activeSlide, quote: null }
      if (!state.activeSheet) return null
      return { element: rangeElement({ sheet: state.activeSheet, ...book.selected() }), quote: null }
    },
    alive(pin) {
      const range = rangeOf(pin.element)
      return range ? sheetName(range.sheet) !== undefined : state.tabs.some((tab) => tab.kind === 'slide' && tab.id === pin.element)
    },
    label(pin) {
      const range = rangeOf(pin.element)
      if (!range) return state.tabs.find((tab) => tab.id === pin.element)?.name || t('Slide')
      const at = pin.element.slice(pin.element.lastIndexOf('!') + 1)
      return `${sheetName(range.sheet) ?? range.sheet}!${at}`
    },
    goTo(pin) {
      const range = rangeOf(pin.element)
      void (range ? book.select(range) : book.showSlide(pin.element))
    },
    async share({ text, picture }) {
      if (session.readOnly) {
        session.tellLookOnly()
        return false
      }
      if (text.trim() && !state.activeSlide) await book.paste(text.replace(/\r\n?/g, '\n').split('\n').map((line) => line.split('\t')))
      else if (text.trim() && !picture) {
        session.notice(t('Select a cell to share the note into.'), 'warning')
        return false
      }
      if (picture) {
        const natural = await naturalSizeOf(pictureUrl(picture))
        const alt = text.trim().slice(0, 120)
        const copy: PictureImport = { data: picture, alt, sourceName: 'scrapbook', sourcePath: null, ...(natural ? { natural } : {}) }
        if (!(await book.insertPicture(copy, natural ? natural.width / natural.height : 4 / 3))) return false
      }
      return true
    },
  }
}
