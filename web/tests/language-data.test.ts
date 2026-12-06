// Help ▸ About ▸ Data and licences (E17.9, D1852, D1854): what the dialog makes of the server's `/api/languages`.
import { describe, expect, it } from 'vitest'
import { languageName, loadLanguageData } from '../app/lib/language-data'

const answer = (status: number, body: unknown): typeof fetch =>
  (async () => new Response(JSON.stringify(body), { status })) as unknown as typeof fetch

describe('the language data of the server', () => {
  it('lists each language and its sources as the server says', async () => {
    const languages = [{ tag: 'de', name: 'German', sources: [{ source: 'igerman98', url: 'https://x', licence: 'GPL' }] }]
    expect(await loadLanguageData(answer(200, { format: 1, languages }))).toEqual({ languages })
  })

  it('says it failed when the server does not answer with it', async () => {
    expect(await loadLanguageData(answer(404, {}))).toBe('failed')
    expect(await loadLanguageData(answer(200, { format: 2, languages: [] }))).toBe('failed')
    expect(await loadLanguageData(answer(200, { format: 1 }))).toBe('failed')
    const offline = (async () => { throw new TypeError('offline') }) as unknown as typeof fetch
    expect(await loadLanguageData(offline)).toBe('failed')
  })

  it('names a language in the language she reads', () => {
    expect(languageName('de', 'de')).toBe('Deutsch')
    expect(languageName('de', 'en')).toBe('German')
    expect(languageName('not a tag!', 'en')).toBe('not a tag!')
  })
})

describe('Data and licences in German', () => {
  it('has every word of the section in the German catalog', async () => {
    const { readFileSync } = await import('node:fs')
    const german = JSON.parse(readFileSync(new URL('../public/i18n/de.json', import.meta.url), 'utf8')) as Record<string, string>
    expect(german['Data and licences']).toBe('Daten und Lizenzen')
    expect(german['Libraries claudia uses']).toBe('Bibliotheken, die claudia verwendet')
    expect(german['The server did not say which language data it has.']).toBeTruthy()
    expect(german['This server has no language data for the writing tools.']).toBeTruthy()
  })
})
