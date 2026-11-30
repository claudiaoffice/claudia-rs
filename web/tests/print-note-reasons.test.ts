// The reasons in the print preview's notes are translated (D1708): the layout library gives each as an English
// template with its values, the web says each through a catalogue entry of its own.
import { readFileSync } from 'node:fs'
import { NOTE_REASONS, reasonInEnglish } from '@claudia/layout'
import { describe, expect, it } from 'vitest'
import { createTranslator } from '~/lib/i18n'
import { reasonText } from '~/lib/print/note-reasons'

const VALUES = { language: 'tlh', sheet: 'Costs', pages: 5000 }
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

  it('says a note without a reason as nothing', () => {
    expect(reasonText({ kind: 'object' }, createTranslator({}))).toBe('')
  })
})
