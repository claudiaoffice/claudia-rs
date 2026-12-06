// What the scrapbook needs of a presentation (E16.7, D1108): a note is pinned to the object selected, or to the slide
// on show; a pin is alive while that object or slide is there; Go shows its slide and selects the object. Sharing puts
// the text on the slide on show in a new text box, and the picture as Insert ▸ Image does (D1923).
import { translate as t } from './i18n'
import type { PictureImport } from './images'
import { naturalSizeOf, pictureUrl, type ScrapbookHost, type ScrapbookPin } from './scrapbook'
import type { SlideSession } from './slide-session'

/** What the host needs of the slides on the page. */
export interface SlidesView {
  /** A text box with these words on the slide on show; its id, or `null` after saying why not. */
  addText: (text: string) => Promise<string | null>
  /** Insert ▸ Image's way: the picture on the slide on show. */
  insertPicture: (picture: PictureImport, aspect: number) => Promise<string | null>
}

export function slidesScrapbookHost(session: SlideSession, view: SlidesView): ScrapbookHost {
  const state = session.state
  const slideNumber = (id: string) => state.slides.findIndex((s) => s.id === id) + 1
  const slideOf = (element: string) => (state.slides.some((s) => s.id === element) ? element : state.objects[element]?.anchor.holder)
  return {
    selection(): ScrapbookPin | null {
      const element = state.selected ?? state.activeSlide
      return element ? { element, quote: null } : null
    },
    alive(pin) {
      return state.slides.some((s) => s.id === pin.element) || pin.element in state.objects
    },
    label(pin) {
      const slide = slideOf(pin.element)
      const where = slide ? t('Slide {n}', { n: slideNumber(slide) }) : pin.element
      const object = state.objects[pin.element]
      return object ? `${where} · ${object.name || session.nameOf(pin.element) || t('object')}` : where
    },
    goTo(pin) {
      const slide = slideOf(pin.element)
      if (!slide) return
      void session.showSlide(slide).then(() => (pin.element in state.objects ? session.select(pin.element) : undefined))
    },
    async share({ text, picture }) {
      if (session.readOnly) {
        session.tellLookOnly()
        return false
      }
      if (!state.activeSlide) {
        session.notice(t('Show a slide to share the note onto.'), 'warning')
        return false
      }
      if (text.trim() && !(await view.addText(text.replace(/\r\n?/g, '\n')))) return false
      if (picture) {
        const natural = await naturalSizeOf(pictureUrl(picture))
        const alt = text.trim().slice(0, 120)
        const copy: PictureImport = { data: picture, alt, sourceName: 'scrapbook', sourcePath: null, ...(natural ? { natural } : {}) }
        if (!(await view.insertPicture(copy, natural ? natural.width / natural.height : 4 / 3))) return false
      }
      return true
    },
  }
}
