// The short lists of Format ▸ Language (E17.7, D1843, D1858): which languages a document, a paragraph or a few words can
// be stated in, the one stated now ticked. A paragraph and a few words get the languages the server has a package for,
// then No Language; the document gets what the print preview offers (the languages the server can hyphenate). Each
// list starts with the choice of stating nothing, so that the next one out decides again: the document's language for
// a paragraph, the paragraph's for a few words. The lists differ from server to server, so they are popovers of the
// page and not entries of the menu definition (D300).
import type { MenuItem } from '../components/MenuBar.vue'
import { languageName, type LanguageData } from './language-data'

/** Stated for words that are never checked (D1843): not the same as nothing stated. */
export const NO_LANGUAGE = 'zxx'

export type LanguageTarget = 'document' | 'paragraph' | 'words'

export interface LanguageChoice {
  tag: string
  name: string
}

/** The languages the server has a package for, by their names in her language, in alphabetical order. */
export function installedChoices(data: LanguageData | 'failed' | null, locale: string): LanguageChoice[] {
  if (!data || data === 'failed') return []
  return sortByName(data.languages.map((l) => ({ tag: l.tag, name: languageName(l.tag, locale) })), locale)
}

/** The languages the print preview offers for the document (those the server can hyphenate), and the document's own
 * when the server has no patterns for it. */
export function documentChoices(hyphenated: readonly { tag: string }[], own: string | null, locale: string): LanguageChoice[] {
  const listed = hyphenated.map((l) => ({ tag: l.tag, name: languageName(l.tag, locale) }))
  if (own && own !== NO_LANGUAGE && !listed.some((l) => sameTag(l.tag, own))) listed.push({ tag: own, name: languageName(own, locale) })
  return sortByName(listed, locale)
}

/** Whether `stated` is `choice`: the same tag, or a region of a choice that names none (`en-GB` is the package `en`). */
export function isChoice(choice: string, stated: string | null | undefined): boolean {
  if (!stated) return false
  return sameTag(choice, stated) || (!choice.includes('-') && stated.toLowerCase().split('-')[0] === choice.toLowerCase())
}

/** The entries of one list: nothing stated, the languages, then No Language (not for the document). `current` is what
 * is stated now (`undefined`: several things, none ticked); `choose` states a tag, or `null` for nothing. */
export function languageItems(
  target: LanguageTarget,
  choices: LanguageChoice[],
  current: string | null | undefined,
  choose: (tag: string | null) => void,
  t: (template: string, params?: Record<string, string | number>) => string,
): MenuItem[] {
  const unstated = { document: t('Not Set'), paragraph: t("The Document's"), words: t("The Paragraph's") }[target]
  const exact = choices.some((c) => sameTag(c.tag, current ?? ''))
  const items: MenuItem[] = [{ label: unstated, checked: current === null, action: () => choose(null) }, { label: '', separator: true }]
  for (const c of choices) {
    const checked = current ? (exact ? sameTag(c.tag, current) : isChoice(c.tag, current)) : false
    items.push({ label: c.name, checked, action: () => choose(c.tag) })
  }
  if (!choices.length) items.push({ label: t('This server has no language packages.'), disabled: true })
  if (target !== 'document') {
    items.push({ label: '', separator: true }, { label: t('No Language'), checked: current === NO_LANGUAGE, action: () => choose(NO_LANGUAGE) })
  }
  return items
}

function sameTag(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase()
}

function sortByName(choices: LanguageChoice[], locale: string): LanguageChoice[] {
  return choices.sort((a, b) => a.name.localeCompare(b.name, locale))
}
