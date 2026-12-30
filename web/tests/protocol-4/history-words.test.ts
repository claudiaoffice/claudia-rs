import { describe, expect, it } from 'vitest'
import { stepWords } from '~/lib/protocol-4/history-words'

const words = (text: string, cut = false) => ({ text, cut })

describe('what a line of the history says', () => {
  it('says what was typed, deleted and replaced, in its words', () => {
    expect(stepWords({ kind: 'typed', words: words('Hello world') })).toBe('typed “Hello world”')
    expect(stepWords({ kind: 'deleted', words: words(' world') })).toBe('deleted “ world”')
    expect(stepWords({ kind: 'replaced', deleted: words('red'), typed: words('blue') })).toBe('replaced “red” with “blue”')
  })

  it('marks words that were cut', () => {
    expect(stepWords({ kind: 'typed', words: words('Once upon', true) })).toBe('typed “Once upon…”')
  })

  it('says what a step without words did', () => {
    expect(stepWords({ kind: 'created' })).toBe('created the document')
    expect(stepWords({ kind: 'new_paragraph' })).toBe('new paragraph')
    expect(stepWords({ kind: 'joined_paragraphs' })).toBe('joined paragraphs')
    expect(stepWords({ kind: 'merged' })).toBe('merged what was written apart')
    expect(stepWords({ kind: 'changed_page' })).toBe('changed the page')
    expect(stepWords({ kind: 'other' })).toBe('changed the document')
  })
})
