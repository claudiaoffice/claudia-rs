// A paragraph's stated language in the printed pages (E17.7, D1858): it is hyphenated by its own patterns, no language
// is not hyphenated at all, and words stated in another language than their paragraph's are not broken.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { beforeAll, describe, expect, it } from 'vitest'
import { layoutText, type TextDocument, type TextParagraph, type TextStyle } from '../src/apps/composes'
import { walk, type GlyphRun } from '../src/display/list'
import { writePdf } from '../src/pdf/writer'
import type { FontSet } from '../src/fonts/fontset'
import type { FontResolver } from '../src/fonts/resolve'
import { here } from './helpers'
import { hyphenatorFor } from './fonts'
import { world } from './world'

let fonts: FontSet
let resolver: FontResolver
beforeAll(async () => ({ fonts, resolver } = await world()))

const STYLES: TextStyle[] = JSON.parse(readFileSync(join(here, 'composes-styles.json'), 'utf8'))
// a narrow page, so that long words are broken, and wide enough for the longest to fit on a line of its own
const NARROW = { paper: 'custom', width: 330000, height: 841890, orientation: 'portrait' as const, margins: [40000, 40000, 40000, 40000] as [number, number, number, number], page_numbers: false }
const GERMAN_WORDS =
  'Die Donaudampfschifffahrtsgesellschaft schloss eine Rechtsschutzversicherung ab, und die Haftpflichtversicherungsgesellschaft ' +
  'bestätigte die Kraftfahrzeughaftpflichtversicherung umgehend.'
const ENGLISH_WORDS =
  'The internationalization of telecommunications infrastructure demands extraordinarily comprehensive standardization, ' +
  'incomprehensibly characteristically.'

function text(paragraphs: TextParagraph[], language: string | null = 'de'): TextDocument {
  return { paragraphs, styles: STYLES, page: NARROW, language }
}

/** The words the layout broke across two lines (the drawn hyphen is not part of a run's text). */
function hyphenatedLines(doc: TextDocument, options: Parameters<typeof layoutText>[3]): string[] {
  const out = layoutText(doc, fonts, resolver, options)
  const runs = out.list.pages.flatMap((p) => [...walk(p.items)].filter((r): r is GlyphRun => r.kind === 'glyphs'))
  const lines = new Map<number, string[]>()
  for (const r of runs) lines.set(r.y, [...(lines.get(r.y) ?? []), r.text])
  const rows = [...lines.values()]
  const source = doc.paragraphs.map((p) => p.text).join('\n')
  const broken: string[] = []
  for (let i = 0; i + 1 < rows.length; i++) {
    const head = /^(\p{L}+)-$/u.exec(rows[i]!.at(-1)!)?.[1]
    if (!head) continue
    const joined = head + /^\p{L}*/u.exec(rows[i + 1]![0]!)![0]
    if (/^\p{L}+$/u.test(joined) && new RegExp(`(^|\\P{L})${joined}(\\P{L}|$)`, 'u').test(source)) broken.push(joined)
  }
  return broken
}

describe('the language a paragraph states, in print', () => {
  const de = hyphenatorFor('de')
  const en = hyphenatorFor('en-GB')

  it('hyphenates a paragraph by the patterns of the language it states, and lists both patterns', () => {
    const doc = text([{ id: 'a', style: 'body', text: GERMAN_WORDS }, { id: 'b', style: 'body', text: ENGLISH_WORDS, language: 'en-GB' }])
    const out = layoutText(doc, fonts, resolver, { hyphenator: de, hyphenators: new Map([['en-GB', en]]) })
    expect(out.notes).toEqual([])
    expect(out.list.hyphenation).toBe(`${de.id} ${en.id}`)
    // the English words broken where the English patterns allow
    const broken = hyphenatedLines(text([{ id: 'b', style: 'body', text: ENGLISH_WORDS, language: 'en-GB' }]), { hyphenator: de, hyphenators: new Map([['en-GB', en]]) })
    expect(broken.length).toBeGreaterThan(0)
    for (const word of broken) expect(en.points(word).length).toBeGreaterThan(0)
  })

  it('says which stated language has no patterns, once, and leaves its paragraphs unbroken', () => {
    const doc = text([
      { id: 'a', style: 'body', text: ENGLISH_WORDS, language: 'fr' },
      { id: 'b', style: 'body', text: ENGLISH_WORDS, language: 'fr' },
      { id: 'c', style: 'body', text: GERMAN_WORDS },
    ])
    const out = layoutText(doc, fonts, resolver, { hyphenator: de, hyphenators: new Map([['fr', null]]) })
    expect(out.notes).toEqual([{ kind: 'hyphenation', reason: 'there are no hyphenation patterns for {language}', values: { language: 'fr' } }])
    const broken = hyphenatedLines(text([doc.paragraphs[0]!]), { hyphenator: de, hyphenators: new Map([['fr', null]]) })
    expect(broken).toEqual([])
  })

  it('never hyphenates a paragraph of no language, and says nothing of it', () => {
    const doc = text([{ id: 'a', style: 'body', text: GERMAN_WORDS, language: 'zxx' }])
    const out = layoutText(doc, fonts, resolver, { hyphenator: de })
    expect(out.notes).toEqual([])
    expect(hyphenatedLines(doc, { hyphenator: de })).toEqual([])
    expect(hyphenatedLines(text([{ id: 'a', style: 'body', text: GERMAN_WORDS }]), { hyphenator: de }).length).toBeGreaterThan(0)
  })

  it('still says when the text has no language and a paragraph states none either', () => {
    const out = layoutText(text([{ id: 'a', style: 'body', text: GERMAN_WORDS }], null), fonts, resolver, {})
    expect(out.notes).toEqual([{ kind: 'hyphenation', reason: 'the text has no language set' }])
    // a paragraph that states one is not "no language set"
    const stated = layoutText(text([{ id: 'a', style: 'body', text: GERMAN_WORDS, language: 'de' }], null), fonts, resolver, { hyphenators: new Map([['de', de]]) })
    expect(stated.notes).toEqual([])
  })

  it('does not break words stated in another language, past a page number filled in before them', () => {
    const plain = { id: 'a', style: 'body', text: GERMAN_WORDS }
    const broken = hyphenatedLines(text([plain]), { hyphenator: de })
    expect(broken.length).toBeGreaterThan(0)
    // every long word stated in English: none of them is broken
    const words = [...GERMAN_WORDS.matchAll(/\p{L}{12,}/gu)].map((m) => ({ start: m.index, end: m.index + m[0].length, language: 'en-GB' }))
    expect(hyphenatedLines(text([{ ...plain, wordLanguages: words }]), { hyphenator: de })).toEqual([])
    // words stated in the paragraph's own language (a region of it) are broken as before
    const swiss = words.map((w) => ({ ...w, language: 'de-CH' }))
    expect(hyphenatedLines(text([{ ...plain, wordLanguages: swiss }]), { hyphenator: de })).toEqual(broken)
    // a page reference at the start ("000" until known) moves the words; they stay unbroken
    const target = { id: 't', style: 'body', text: 'Ziel' }
    const referring = { ...plain, text: ' ' + GERMAN_WORDS, pageRefs: [{ at: 0, target: 't' }], wordLanguages: words.map((w) => ({ ...w, start: w.start + 1, end: w.end + 1 })) }
    expect(hyphenatedLines(text([referring, target]), { hyphenator: de })).toEqual([])
  })

  it('keeps the document’s language in the PDF, whatever its paragraphs state (D1858)', () => {
    const doc = text([{ id: 'a', style: 'body', text: GERMAN_WORDS }, { id: 'b', style: 'body', text: ENGLISH_WORDS, language: 'en-GB' }])
    const out = layoutText(doc, fonts, resolver, { hyphenator: de, hyphenators: new Map([['en-GB', en]]) })
    const pdf = new TextDecoder('latin1').decode(writePdf(out.list.pages, fonts, () => undefined, { title: 'Brief', lang: 'de' }, { compress: false }))
    expect(pdf.match(/\/Lang \(([^)]*)\)/g)).toEqual(['/Lang (de)'])
  })
})
