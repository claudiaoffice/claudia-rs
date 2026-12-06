// The offer on a slide (E10.5, D1533, mock A in `notes/mockups/creates-layouts-offer.svg`): a change on a slide to a
// box that takes a placeholder put the slide on a provisional layout of its own, a copy of the one it followed. While
// the slide follows such a layout nobody named yet, the strip under the slide offers Update layout · n slides
// instead, New layout from this slide and Undo. These are the rules that need no page.
import { translate as t } from './i18n'
import type { LayoutInfo } from './layout-editor'

/** An open offer: the provisional layout the slide follows, the layout it was copied from, and how many slides an
 *  update of that one reaches (those that follow it, and this one). */
export interface Offer {
  provisional: LayoutInfo
  parent: LayoutInfo
  slides: number
}

/** The offer open on a slide that follows `layout`, or `null`: none for an ordinary or a named layout, nor for one
 *  whose parent is gone or that an older server does not say. */
export function offerOf(layouts: readonly LayoutInfo[], layout: string | undefined): Offer | null {
  const provisional = layouts.find((l) => l.id === layout)
  if (!provisional?.to_name || !provisional.parent) return null
  const parent = layouts.find((l) => l.id === provisional.parent)
  // the slides on the provisional layout come back with the update: the changed one, and any added after it
  return parent ? { provisional, parent, slides: parent.slides + Math.max(provisional.slides, 1) } : null
}

/** What the strip says: that the slide's layout was changed, and who else follows the layout it came from. */
export function offerSaid(offer: Offer): string {
  const others = offer.slides - 1
  const who =
    others === 0
      ? t('Only this slide follows “{name}”.', { name: offer.parent.name })
      : others === 1
        ? t('This slide and 1 other follow “{name}”.', { name: offer.parent.name })
        : t('This slide and {n} others follow “{name}”.', { n: others, name: offer.parent.name })
  return `${t('You changed this slide’s layout.')} ${who}`
}

/** The words of the button that updates the layout for every slide that follows it. */
export const updateSaid = (offer: Offer): string =>
  offer.slides === 1 ? t('Update layout · 1 slide instead') : t('Update layout · {n} slides instead', { n: offer.slides })
