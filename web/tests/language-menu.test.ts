// The short lists of Format ▸ Language (E17.7, D1858): the languages the server has a package for, then No Language;
// the document's from the print preview's; nothing stated first; the one stated now ticked.
import { describe, expect, it, vi } from 'vitest'
import { documentChoices, installedChoices, isChoice, languageItems, NO_LANGUAGE } from '~/lib/language-menu'

const t = (template: string) => template
const data = { languages: [{ tag: 'en', name: 'English', sources: [] }, { tag: 'de', name: 'German', sources: [] }] }

describe('the lists of Format ▸ Language', () => {
  it('lists the server’s packages by their names in her language, in alphabetical order', () => {
    expect(installedChoices(data, 'en')).toEqual([{ tag: 'en', name: 'English' }, { tag: 'de', name: 'German' }])
    expect(installedChoices(data, 'de').map((c) => c.name)).toEqual(['Deutsch', 'Englisch'])
    expect(installedChoices('failed', 'en')).toEqual([])
  })

  it('offers the document what the print preview offers, and its own language when the server cannot hyphenate it', () => {
    expect(documentChoices([{ tag: 'de' }, { tag: 'en-GB' }], 'fr', 'en').map((c) => c.tag)).toEqual(['en-GB', 'fr', 'de'])
    expect(documentChoices([{ tag: 'de' }], NO_LANGUAGE, 'en').map((c) => c.tag)).toEqual(['de'])
  })

  it('a paragraph: the document’s first, the languages, then No Language, the stated one ticked', () => {
    const items = languageItems('paragraph', installedChoices(data, 'en'), 'en-GB', () => {}, t)
    expect(items.map((i) => (i.separator ? '—' : `${i.checked ? '✓' : ''}${i.label}`))).toEqual(["The Document's", '—', '✓English', 'German', '—', 'No Language'])
  })

  it('a few words: the paragraph’s first, and No Language ticked when it is stated', () => {
    const items = languageItems('words', installedChoices(data, 'en'), NO_LANGUAGE, () => {}, t)
    expect(items[0]!.label).toBe("The Paragraph's")
    expect(items.filter((i) => i.checked).map((i) => i.label)).toEqual(['No Language'])
  })

  it('ticks nothing for words in several languages, and nothing stated when nothing is', () => {
    expect(languageItems('words', installedChoices(data, 'en'), undefined, () => {}, t).some((i) => i.checked)).toBe(false)
    expect(languageItems('paragraph', installedChoices(data, 'en'), null, () => {}, t)[0]!.checked).toBe(true)
  })

  it('the document: Not Set and no No Language; a region is ticked only as itself when the list has it', () => {
    const items = languageItems('document', documentChoices([{ tag: 'en-GB' }, { tag: 'en-US' }], null, 'en'), 'en-US', () => {}, t)
    expect(items[0]!.label).toBe('Not Set')
    expect(items.filter((i) => i.checked).map((i) => i.label)).toEqual(['American English'])
    expect(items.some((i) => i.label === 'No Language')).toBe(false)
  })

  it('states what she chooses, and nothing for the first entry', () => {
    const choose = vi.fn()
    const items = languageItems('paragraph', installedChoices(data, 'en'), null, choose, t)
    items[2]!.action!()
    items[0]!.action!()
    expect(choose.mock.calls).toEqual([['en'], [null]])
  })

  it('says so when the server has no language packages', () => {
    expect(languageItems('words', [], null, () => {}, t).some((i) => i.disabled)).toBe(true)
  })

  it('takes a region as the package of its language', () => {
    expect([isChoice('en', 'en-GB'), isChoice('en-GB', 'en'), isChoice('de', null)]).toEqual([true, false, false])
  })
})
