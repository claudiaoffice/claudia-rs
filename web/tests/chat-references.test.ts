import { describe, expect, it } from 'vitest'
import { encodeChatReference, freeSheetName, hashAt, insertChatReference, matches, plainChat, splitChatReferences, chatReferenceIds, withCurrentNames, withChatReference, type Thing } from '~/lib/chat-references'

const thing = (id: string, name: string, kind: Thing['kind'] = 'text'): Thing => ({ id, name, kind })

describe('a reference in the text of a message', () => {
  it('[must not break: E5.20] stores the id and the name it had, and reads back as the same', () => {
    const text = `Look at ${encodeChatReference('o7', 'Figure 1')} please`
    expect(splitChatReferences(text)).toEqual([
      { type: 'text', text: 'Look at ' },
      { type: 'reference', id: 'o7', name: 'Figure 1' },
      { type: 'text', text: ' please' },
    ])
  })
  it('survives brackets, backslashes and a hash in the name', () => {
    const name = 'Q[1] \\ #2 (draft)'
    expect(splitChatReferences(encodeChatReference('x1', name))).toEqual([{ type: 'reference', id: 'x1', name }])
  })
  it('leaves a plain #1 and anything that only looks like a reference as text', () => {
    for (const text of ['see #1', '[#1](http://example.org)', '[#1](thing:)', '[#1(thing:a)', 'a [b](thing:c)']) {
      expect(splitChatReferences(text)).toEqual([{ type: 'text', text }])
    }
  })
  it('finds every reference, in order', () => {
    const text = `${encodeChatReference('a', 'A')} and ${encodeChatReference('b', 'B')} and ${encodeChatReference('a', 'A')}`
    expect(chatReferenceIds(text)).toEqual(['a', 'b', 'a'])
    expect(splitChatReferences(text).filter((s) => s.type === 'reference')).toHaveLength(3)
  })
  it('is written for somebody who cannot see references as the name behind a hash, the name it is now', () => {
    const text = `Check ${encodeChatReference('o7', 'Figure 1')}.`
    expect(plainChat(text)).toBe('Check #Figure 1.')
    expect(plainChat(text, (id) => (id === 'o7' ? 'Revenue chart' : undefined))).toBe('Check #Revenue chart.')
    expect(plainChat(text, () => undefined)).toBe('Check #Figure 1.')
  })
})

describe('typing a hash', () => {
  it('opens at a # that starts a word, with what was typed after it', () => {
    expect(hashAt('see #fig', 8)).toEqual({ start: 4, query: 'fig' })
    expect(hashAt('#', 1)).toEqual({ start: 0, query: '' })
    expect(hashAt('see #text b', 11)).toEqual({ start: 4, query: 'text b' })
  })
  it('is closed when the # is in the middle of a word, behind the caret, or a line away', () => {
    expect(hashAt('issue#12', 8)).toBeNull()
    expect(hashAt('see #fig', 3)).toBeNull()
    expect(hashAt('see #fig\nnext', 13)).toBeNull()
    expect(hashAt('no hash here', 12)).toBeNull()
  })
  it('is closed when the query has grown longer than any name', () => {
    expect(hashAt(`#${'x'.repeat(61)}`, 62)).toBeNull()
  })
  it('uses the last # before the caret', () => {
    expect(hashAt('#a and #b', 9)).toEqual({ start: 7, query: 'b' })
  })
})

describe('what the list offers', () => {
  const all = [thing('1', 'Figure 2', 'image'), thing('2', 'Revenue figure'), thing('3', 'Slide 1', 'slide'), thing('4', 'Figure 1', 'image'), thing('5', 'Text box 1')]
  it('is every thing for an empty query, by name', () => {
    expect(matches(all, '').map((t) => t.name)).toEqual(['Figure 1', 'Figure 2', 'Revenue figure', 'Slide 1', 'Text box 1'])
  })
  it('puts names that start with the query before names that only contain it, ignoring capitals and spaces', () => {
    expect(matches(all, 'FIG').map((t) => t.name)).toEqual(['Figure 1', 'Figure 2', 'Revenue figure'])
    expect(matches(all, '  figure   1 ').map((t) => t.name)).toEqual(['Figure 1'])
  })
  it('knows "1" matches the things with a 1 and nothing else', () => {
    expect(matches(all, '1').map((t) => t.name)).toEqual(['Figure 1', 'Slide 1', 'Text box 1'])
  })
  it('is short', () => {
    const many = Array.from({ length: 30 }, (_, i) => thing(`i${i}`, `Item ${i}`))
    expect(matches(many, '', 5)).toHaveLength(5)
  })
})

describe('the list in a long text (D1312, Q5 of the names review)', () => {
  const worked = (id: string, n: number, words: string, inSight: boolean): Thing => ({ id, name: `Paragraph ${n}`, kind: 'paragraph', generic: { words, inSight } })
  const text: Thing[] = [
    worked('b1', 1, 'Both parties keep a copy', false),
    worked('b11', 11, 'The terms apply from the day', true),
    worked('b12', 12, 'Payment is due', true),
    { id: 'b40', name: 'Terms', kind: 'paragraph' },
    worked('b9', 9, 'Notices are sent in writing', true),
    { id: 'b2', name: 'Introduction', kind: 'heading' },
    worked('b300', 300, 'determined by the court', false),
  ]
  it('offers what a person named and the headings first, then the paragraphs in sight in the order of the text', () => {
    expect(matches(text, '').map((t) => t.name)).toEqual(['Introduction', 'Terms', 'Paragraph 11', 'Paragraph 12', 'Paragraph 9'])
  })
  it('makes room for the named things before the paragraphs in sight', () => {
    expect(matches(text, '', 3).map((t) => t.name)).toEqual(['Introduction', 'Terms', 'Paragraph 11'])
  })
  it('searches the whole text when she types, by name and then by the first words', () => {
    expect(matches(text, 'ter').map((t) => t.name)).toEqual(['Terms', 'Paragraph 11', 'Paragraph 300'])
    expect(matches(text, 'court').map((t) => t.name)).toEqual(['Paragraph 300'])
    expect(matches(text, 'paragraph 30').map((t) => t.name)).toEqual(['Paragraph 300'])
  })
})

describe('picking a thing', () => {
  it('puts the reference where the #… was, and the caret behind it and the space that follows', () => {
    const typed = 'look at #fig now'
    const hash = hashAt(typed, 12)!
    const done = withChatReference(typed, hash, 12, thing('o7', 'Figure 1'))
    const reference = encodeChatReference('o7', 'Figure 1')
    expect(done.text).toBe(`look at ${reference} now`)
    expect(done.caret).toBe(`look at ${reference} `.length)
  })
  it('adds a space at the end of the text, so that writing goes on', () => {
    const done = withChatReference('see #fi', hashAt('see #fi', 7)!, 7, thing('o7', 'Figure 1'))
    expect(done.text).toBe(`see ${encodeChatReference('o7', 'Figure 1')} `)
    expect(done.caret).toBe(done.text.length)
  })
  it('adds no second space when one follows already', () => {
    const typed = '#fig '
    const done = withChatReference(typed, hashAt(typed, 4)!, 4, thing('o7', 'Figure 1'))
    expect(done.text).toBe(`${encodeChatReference('o7', 'Figure 1')} `)
  })
})

describe('writing a reference at the caret (click to reference, Reference in Chat)', () => {
  const thing = { id: 'o7', name: 'Figure 1', kind: 'shape' as const }
  const reference = encodeChatReference('o7', 'Figure 1')

  it('puts a space before it unless there is one, and one after it unless there is one', () => {
    expect(insertChatReference('', 0, thing)).toEqual({ text: `${reference} `, caret: reference.length + 1 })
    expect(insertChatReference('look at', 7, thing).text).toBe(`look at ${reference} `)
    expect(insertChatReference('look at ', 8, thing).text).toBe(`look at ${reference} `)
    const middle = insertChatReference('see now', 3, thing)
    expect(middle.text).toBe(`see ${reference} now`)
    expect(middle.caret).toBe(`see ${reference} `.length)
  })
})

describe('the names a message is sent with', () => {
  it('are the names the things have now, and the written ones for what is not known', () => {
    const text = `${encodeChatReference('a', 'Old')} and ${encodeChatReference('b', 'Kept')}`
    expect(withCurrentNames(text, (id) => (id === 'a' ? 'New' : undefined))).toBe(`${encodeChatReference('a', 'New')} and ${encodeChatReference('b', 'Kept')}`)
  })
})

describe('the name a new sheet is offered (UX-76, D550)', () => {
  it('is the word for a sheet with the first free number, written as the first sheet is ("Sheet1")', () => {
    expect(freeSheetName('Sheet', ['Sheet1'])).toBe('Sheet2')
  })
  it('is free among every name of the document, whatever the capitals and spaces', () => {
    expect(freeSheetName('Sheet', ['Sheet1', 'sheet2', ' SHEET3 ', 'Chart 1'])).toBe('Sheet4')
  })
  it('takes a number that is free again', () => {
    expect(freeSheetName('Sheet', ['Budget', 'Sheet2'])).toBe('Sheet1')
  })
  it('is in the language the word is given in', () => {
    expect(freeSheetName('Blatt', ['Sheet1', 'Blatt1'])).toBe('Blatt2')
  })
})
