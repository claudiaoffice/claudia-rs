// The preview of Update layout · n slides instead (E10.5, mocks E and F in `notes/mockups/creates-layouts-preview.svg`):
// the server works the update out on a scratch copy and says, for each slide it reaches, which boxes change, which stay
// as free boxes and which go (`update_layout_preview`). The page draws each slide before from what it holds now and after
// from that, outlines the frames that change, and says it all in words for the list (BITV). Nothing is changed.
import { translate as t } from './i18n'
import type { SlideObject } from './slide-session'

/** A box as it would be after the update; `text` when its words change (a footer of the layout). */
export interface Changed {
  id: string
  x: number
  y: number
  w: number
  h: number
  rotation: number
  style: string
  text?: string
}

/** What the update does to one slide. `here`: the slide the change was made on; `changed` holds its boxes and the
 *  objects of its layout drawn on it (a logo) that change; `taken_off`, the objects of its layout no longer drawn. */
export interface Reached {
  slide: string
  here: boolean
  changed: Changed[]
  freed: string[]
  removed: string[]
  taken_off?: string[]
}

export interface Preview {
  /** The name of the layout that would be updated. */
  layout: string
  slides: Reached[]
}

/** What is drawn for a slide after the update: what is drawn now, with the boxes that change as they will be and those
 *  that go left out. An object that does not change is the same object. */
export function afterObjects(painted: readonly SlideObject[], reached: Reached): SlideObject[] {
  const changed = new Map(reached.changed.map((c) => [c.id, c]))
  const removed = new Set([...reached.removed, ...(reached.taken_off ?? [])])
  return painted
    .filter((o) => !removed.has(o.id))
    .map((o) => {
      const c = changed.get(o.id)
      if (!c) return o
      const paragraph = c.text !== undefined && o.paragraph ? { ...o.paragraph, text: c.text, runs: [] } : o.paragraph
      return { ...o, w: c.w, h: c.h, rotation: c.rotation, style: c.style, paragraph, anchor: { ...o.anchor, x: c.x, y: c.y } } as SlideObject
    })
}

/** The frames outlined on a slide after the update: those of the boxes that change, as they will be. */
export const outlined = (reached: Reached): { x: number; y: number; w: number; h: number }[] => reached.changed.map(({ x, y, w, h }) => ({ x, y, w, h }))

/** The counts under the thumbnails, as sentences; one that would say none is left out. */
export function previewSaid(preview: Preview): string[] {
  const others = preview.slides.filter((r) => !r.here)
  const changing = others.filter((r) => r.changed.length).length
  const freeing = others.filter((r) => r.freed.length).length
  const removed = others.reduce((n, r) => n + r.removed.length, 0)
  const takenOff = others.filter((r) => r.taken_off?.length).length
  const here = preview.slides.length - others.length
  return [
    changing === 0 ? '' : changing === 1 ? t('1 slide changes') : t('{n} slides change', { n: changing }),
    freeing === 0 ? '' : freeing === 1 ? t('1 slide keeps its text as a free box') : t('{n} slides keep their text as free boxes', { n: freeing }),
    removedSaid(removed),
    takenOff === 0 ? '' : takenOff === 1 ? t('1 slide loses an object of its layout') : t('{n} slides lose an object of their layout', { n: takenOff }),
    here === 0 ? '' : here === 1 ? t('1 slide is the one you changed') : t('{n} slides are the ones you changed', { n: here }),
  ].filter(Boolean)
}

const removedSaid = (n: number): string => (n === 0 ? '' : n === 1 ? t('1 empty box is removed') : t('{n} empty boxes are removed', { n }))

const takenOffSaid = (n: number): string =>
  n === 0 ? '' : n === 1 ? t('1 object of the layout is no longer drawn') : t('{n} objects of the layout are no longer drawn', { n })

/** What happens to one slide, in words, for the list. */
export function slideSaid(reached: Reached): string {
  if (reached.here) return t('the slide you changed')
  const changed = reached.changed.length
  const freed = reached.freed.length
  const said = [
    changed === 0 ? '' : changed === 1 ? t('1 box moves or changes') : t('{n} boxes move or change', { n: changed }),
    freed === 0 ? '' : freed === 1 ? t('its text stays as a free box') : t('{n} texts stay as free boxes', { n: freed }),
    removedSaid(reached.removed.length),
    takenOffSaid(reached.taken_off?.length ?? 0),
  ].filter(Boolean)
  return said.length ? said.join(' · ') : t('nothing changes')
}
