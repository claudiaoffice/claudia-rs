import { describe, expect, it } from 'vitest'
import { backPastContents, beforeLast, endOfText, pastContents, pastTable, tableAbove, tableBelow, type PathParagraph } from '~/lib/text-path'

// "Before" with two tables after it, then "After"; and a text that ends with a table
const TWO: PathParagraph[] = [
  { id: 'b1', length: 6, tables: ['o1', 'o2'] },
  { id: 'b2', length: 5, tables: [] },
]
const AT_THE_END: PathParagraph[] = [
  { id: 'b1', length: 6, tables: [] },
  { id: 'b2', length: 5, tables: ['o1'] },
]

describe('where the caret goes when it leaves a table (D1330, D1331)', () => {
  it('after: into the next table of the same paragraph, else to the start of the next paragraph', () => {
    expect(pastTable(TWO, 'o1', 'after')).toEqual({ kind: 'table', object: 'o2', where: 'first' })
    expect(pastTable(TWO, 'o2', 'after')).toEqual({ kind: 'text', paragraph: 'b2', offset: 0 })
  })

  it('after the table that ends the text: a paragraph is to be made after its paragraph', () => {
    expect(pastTable(AT_THE_END, 'o1', 'after')).toEqual({ kind: 'new', after: 'b2' })
  })

  it('before: into the last row of the table before it, else to the end of the paragraph it hangs from', () => {
    expect(pastTable(TWO, 'o2', 'before')).toEqual({ kind: 'table', object: 'o1', where: 'lastRow' })
    expect(pastTable(TWO, 'o1', 'before')).toEqual({ kind: 'text', paragraph: 'b1', offset: 6 })
  })

  it('a table that is not on the path goes nowhere', () => {
    expect(pastTable(TWO, 'o9', 'after')).toBeNull()
  })
})

describe('which table the words lead into', () => {
  it('down from a paragraph: its first table; up from the next paragraph: the last table of the one before', () => {
    expect(tableBelow(TWO, 'b1')).toBe('o1')
    expect(tableBelow(TWO, 'b2')).toBeNull()
    expect(tableAbove(TWO, 'b2')).toBe('o2')
    expect(tableAbove(TWO, 'b1')).toBeNull()
  })
})

// "Before", "After", the title "Contents" and a table of contents (the caret steps over it), at the end or not
const CONTENTS_LAST: PathParagraph[] = [
  { id: 'b1', length: 6, tables: [] },
  { id: 'b2', length: 5, tables: [] },
  { id: 'b3', length: 8, tables: [] },
  { id: 'toc', length: 0, tables: [], contents: true },
]
const CONTENTS_THEN_WORDS: PathParagraph[] = [...CONTENTS_LAST, { id: 'b4', length: 4, tables: [] }]

describe('the end of the text (D1780)', () => {
  it('[must not break: UX-104] after a table or a table of contents that ends the text: a paragraph to be made', () => {
    // The key risk of UX-104: the end of the text is a place the caret cannot reach.
    expect(endOfText(AT_THE_END)).toEqual({ kind: 'new', after: 'b2' })
    expect(endOfText(CONTENTS_LAST)).toEqual({ kind: 'new', after: 'toc' })
  })

  it('after words, or an object that floats from the last paragraph: the end of the last paragraph', () => {
    expect(endOfText(TWO)).toEqual({ kind: 'text', paragraph: 'b2', offset: 5 })
    expect(endOfText(CONTENTS_THEN_WORDS)).toEqual({ kind: 'text', paragraph: 'b4', offset: 4 })
  })

  it('a text with no paragraph has no end to go to', () => {
    expect(endOfText([])).toBeNull()
  })
})

describe('the keys around a table of contents (D1784)', () => {
  it('forward from the paragraph before one that ends the text: past it, into a paragraph to be made', () => {
    expect(pastContents(CONTENTS_LAST, 'b3')).toEqual({ kind: 'new', after: 'toc' })
  })

  it('forward from a paragraph a table hangs from: into the table first, not past both', () => {
    const tableThenContents = CONTENTS_LAST.map((b) => (b.id === 'b3' ? { ...b, tables: ['o1'] } : b))
    expect(pastContents(tableThenContents, 'b3')).toBeNull()
  })

  it('forward elsewhere: nothing to do, the caret steps over it by itself', () => {
    expect(pastContents(CONTENTS_THEN_WORDS, 'b3')).toBeNull()
    expect(pastContents(CONTENTS_LAST, 'b2')).toBeNull()
  })

  it('back from the paragraph after one: to the end of the paragraph before it, nothing joined', () => {
    expect(backPastContents(CONTENTS_THEN_WORDS, 'b4')).toEqual({ kind: 'text', paragraph: 'b3', offset: 8 })
  })

  it('back from a paragraph that has no table of contents before it: nothing to do', () => {
    expect(backPastContents(CONTENTS_THEN_WORDS, 'b2')).toBeNull()
    expect(backPastContents([{ id: 'toc', length: 0, tables: [], contents: true }, { id: 'b1', length: 0, tables: [] }], 'b1')).toEqual({
      kind: 'text',
      paragraph: 'b1',
      offset: 0,
    })
  })
})

describe('back from a paragraph made after what ended the text (UX-109)', () => {
  const made: PathParagraph = { id: 'new', length: 0, tables: [] }

  it('goes into the table before it, or to the words before a table of contents', () => {
    expect(beforeLast([...AT_THE_END, made])).toEqual({ kind: 'table', object: 'o1', where: 'lastRow' })
    const contents: PathParagraph[] = [{ id: 'b1', length: 6, tables: [] }, { id: 'toc', length: 0, tables: [], contents: true }, made]
    expect(beforeLast(contents)).toEqual({ kind: 'text', paragraph: 'b1', offset: 6 })
  })

  it('goes nowhere from a text that has neither', () => {
    expect(beforeLast([made])).toBeNull()
    expect(beforeLast([])).toBeNull()
  })
})
