// The reasons in the print preview's notes are translated (D1708): the layout library gives each as an English
// template with its values, the web says each through a catalogue entry of its own.
import { readFileSync } from 'node:fs'
import { NOTE_REASONS, reasonInEnglish } from '@claudia/layout'
import { describe, expect, it } from 'vitest'
import { createTranslator } from '~/lib/i18n'
import { noteSentence, reasonText } from '~/lib/print/note-reasons'

const VALUES = { language: 'tlh', sheet: 'Costs', pages: 5000, signs: '你 好 🙂', more: 3 }
const catalog = (language: string) => JSON.parse(readFileSync(new URL(`../public/i18n/${language}.json`, import.meta.url), 'utf8')) as Record<string, string>

describe('the reasons of the print notes (D1708)', () => {
  it('says every reason the layout gives, in the layout’s own English when no language is loaded', () => {
    const english = createTranslator({})
    for (const reason of NOTE_REASONS) expect(reasonText({ kind: 'object', reason, values: VALUES }, english)).toBe(reasonInEnglish(reason, VALUES))
  })

  it('has a German translation of every one, with the values in it', () => {
    const german = createTranslator(catalog('de'))
    for (const reason of NOTE_REASONS) expect(reasonText({ kind: 'object', reason, values: VALUES }, german)).not.toBe(reasonInEnglish(reason, VALUES))
    expect(reasonText({ kind: 'object', reason: 'its container has not been drawn yet' }, german)).toBe('der Container ist noch nicht gezeichnet')
    expect(reasonText({ kind: 'sheet', reason: '“{sheet}” has nothing to print', values: VALUES }, german)).toContain('„Costs“')
  })

  it('names the language a hyphenation note is about, when told how (E17.7)', () => {
    const note = { kind: 'hyphenation' as const, reason: 'there are no hyphenation patterns for {language}' as const, values: { language: 'fr' } }
    expect(reasonText(note, createTranslator({}), (tag) => (tag === 'fr' ? 'French' : tag))).toBe('there are no hyphenation patterns for French')
    expect(reasonText(note, createTranslator({}))).toBe('there are no hyphenation patterns for fr')
  })

  it('says a note without a reason as nothing', () => {
    expect(reasonText({ kind: 'object' }, createTranslator({}))).toBe('')
  })

  it('names the signs that can’t be printed, and says that the rest is (E18.10, D3291)', () => {
    const few = { kind: 'signs' as const, reason: 'the font has no letters for {signs}' as const, values: { signs: '你 好 🙂' } }
    const many = { kind: 'signs' as const, reason: 'the font has no letters for {signs} and {more} more' as const, values: { signs: '你 好', more: 3 } }
    expect(noteSentence(few, createTranslator({}))).toBe("Some signs can't be printed: the font has no letters for 你 好 🙂. A box stands in their place, and the rest is printed.")
    const german = createTranslator(catalog('de'))
    expect(noteSentence(few, german)).toBe('Manche Zeichen können nicht gedruckt werden: die Schrift hat keine Buchstaben für 你 好 🙂. An ihrer Stelle steht ein Kästchen, der Rest wird gedruckt.')
    expect(noteSentence(many, german)).toContain('für 你 好 und 3 weitere.')
  })

  it('says each kind of note in a sentence of its own', () => {
    const english = createTranslator({})
    const reason = 'there is nothing to print' as const
    expect(noteSentence({ kind: 'font', requested: 'Papyrus', used: 'Inter' }, english)).toContain('“Papyrus” is not on this server')
    expect(noteSentence({ kind: 'hyphenation', reason: 'the text has no language set' }, english)).toBe('Not hyphenated: the text has no language set.')
    expect(noteSentence({ kind: 'sheet', reason }, english)).toBe('Sheet: there is nothing to print.')
    expect(noteSentence({ kind: 'object', reason: 'masks are left out', partial: true }, english)).toBe('A picture is printed without some of it: masks are left out.')
    expect(noteSentence({ kind: 'object', reason: 'its table is missing' }, english)).toBe('An object cannot be printed: its table is missing.')
  })
})
