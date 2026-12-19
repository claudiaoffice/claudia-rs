import { describe, expect, it } from 'vitest'
import type { CharId, TextChunk, TextParagraph } from '~/lib/protocol-4.generated'
import { applyOperations, charactersOf, OutOfStep, paragraphsOf, renamed, type WindowParagraph } from '~/lib/protocol-4/window-text'

const A = 'a000000000000001'
const B = 'b000000000000002'

function chunk(series: string, start: number, text: string, author: string | null = 'Ana'): TextChunk {
  return { series, start, text, author, via: null }
}

function paragraph(id: CharId, ...chunks: TextChunk[]): TextParagraph {
  return { id, style: 'body', chunks }
}

/** "¶Hi " as #1050's example has it: the break A1, then A2–A4. */
const HI: TextParagraph[] = [paragraph([A, 1], chunk(A, 2, 'Hi '))]

function texts(paragraphs: readonly WindowParagraph[]): string[] {
  return paragraphs.map((p) => p.chunks.map((c) => c.text).join(''))
}

describe('the text a window holds, as paragraphs of text chunks (Taiga #1055)', () => {
  it('reads the paragraphs it is given, each break before its characters', () => {
    const text = paragraphsOf(HI)
    expect(charactersOf(text).map((c) => c.ch)).toEqual([' ', 'H', 'i', ' '])
    expect(charactersOf(text)[2]?.id).toEqual([A, 3])
  })

  it('counts an emoji as one character of its chunk', () => {
    const text = paragraphsOf([paragraph([A, 1], chunk(A, 2, 'a\u{1F600}b'))])
    expect(charactersOf(text).map((c) => c.id[1])).toEqual([1, 2, 3, 4])
  })

  it('puts typed characters in after one it holds, and keeps consecutive ids in one chunk', () => {
    const text = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 4], chunk: chunk(A, 5, 'hello') }])
    expect(texts(text)).toEqual(['Hi hello'])
    expect(text[0]?.chunks).toEqual([chunk(A, 2, 'Hi hello')])
  })

  it('splits a chunk where another series is typed into it', () => {
    const text = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 2], chunk: chunk('~1', 1, 'e') }])
    expect(text[0]?.chunks).toEqual([chunk(A, 2, 'H'), chunk('~1', 1, 'e'), chunk(A, 3, 'i ')])
  })

  it('splits a paragraph at a new break, and puts one at the head of the text above the first', () => {
    let text = applyOperations(paragraphsOf(HI), [{ op: 'paragraph', after: [A, 2], paragraph: [B, 1], style: 'body' }])
    expect(texts(text)).toEqual(['H', 'i '])
    expect(text[1]?.id).toEqual([B, 1])
    text = applyOperations(text, [{ op: 'paragraph', after: null, paragraph: [B, 2], style: 'body' }])
    expect(texts(text)).toEqual(['', 'H', 'i '])
    expect(text[1]?.id).toEqual([A, 1])
  })

  it('deletes character ranges, and joins two paragraphs where their break goes', () => {
    let text = applyOperations(paragraphsOf(HI), [
      { op: 'paragraph', after: [A, 2], paragraph: [B, 1], style: 'body' },
      { op: 'delete', char_ranges: [{ from: [A, 3], to: [A, 3] }] },
    ])
    expect(texts(text)).toEqual(['H', ' '])
    text = applyOperations(text, [{ op: 'delete', char_ranges: [{ from: [B, 1], to: [B, 1] }] }])
    expect(texts(text)).toEqual(['H '])
  })

  it('moves paragraphs and changes a style', () => {
    const three = paragraphsOf([paragraph([A, 1], chunk(A, 2, 'one')), paragraph([A, 5], chunk(A, 6, 'two')), paragraph([A, 9], chunk(A, 10, 'six'))])
    const moved = applyOperations(three, [
      { op: 'move', first: [A, 1], last: [A, 5], before: null },
      { op: 'style', paragraph: [A, 9], style: 'heading' },
    ])
    expect(texts(moved)).toEqual(['six', 'one', 'two'])
    expect(moved[0]?.style).toBe('heading')
  })

  it('is out of step when an operation names a character it does not hold', () => {
    expect(() => applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [B, 9], chunk: chunk(B, 10, 'x') }])).toThrow(OutOfStep)
    expect(() => applyOperations(paragraphsOf(HI), [{ op: 'delete', char_ranges: [{ from: [B, 1], to: [A, 2] }] }])).toThrow(OutOfStep)
  })

  it('is out of step when characters would come before the first break', () => {
    expect(() => applyOperations(paragraphsOf(HI), [{ op: 'insert', after: null, chunk: chunk(B, 1, 'x') }])).toThrow(OutOfStep)
    expect(() => applyOperations(paragraphsOf(HI), [{ op: 'delete', char_ranges: [{ from: [A, 1], to: [A, 1] }] }])).toThrow(OutOfStep)
  })

  it('applies the operations of one change together: a failing one leaves the text as it was', () => {
    const before = paragraphsOf(HI)
    expect(() =>
      applyOperations(before, [
        { op: 'insert', after: [A, 4], chunk: chunk(A, 5, 'x') },
        { op: 'delete', char_ranges: [{ from: [B, 1], to: [B, 1] }] },
      ]),
    ).toThrow(OutOfStep)
    expect(texts(before)).toEqual(['Hi '])
  })
})

describe('renaming a lock session’s provisional ids (named, D3120)', () => {
  it('renames each provisional character to the id it became, and nothing drawn changes', () => {
    const typed = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 4], chunk: chunk('~1', 1, 'hello') }])
    const text = renamed(typed, { series: '~1', ids: [{ from: 1, to: [A, 5], count: 5 }] })
    expect(text[0]?.chunks).toEqual([chunk(A, 2, 'Hi hello')])
  })

  it('renames a chunk whose characters became ids of several runs of counters', () => {
    const typed = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 4], chunk: chunk('~2', 3, 'orld') }])
    const text = renamed(typed, {
      series: '~2',
      ids: [
        { from: 3, to: [A, 10], count: 2 },
        { from: 5, to: [A, 20], count: 2 },
      ],
    })
    expect(charactersOf(text).slice(4).map((c) => c.id)).toEqual([[A, 10], [A, 11], [A, 20], [A, 21]])
  })

  it('leaves the other series alone', () => {
    const typed = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 4], chunk: chunk('~2', 1, 'x') }])
    expect(renamed(typed, { series: '~1', ids: [{ from: 1, to: [A, 5], count: 1 }] })).toEqual(typed)
  })

  it('is out of step when a provisional character of the series is named in no entry', () => {
    const typed = applyOperations(paragraphsOf(HI), [{ op: 'insert', after: [A, 4], chunk: chunk('~1', 1, 'ab') }])
    expect(() => renamed(typed, { series: '~1', ids: [{ from: 1, to: [A, 5], count: 1 }] })).toThrow(OutOfStep)
  })
})

describe('a text with no paragraph', () => {
  it('holds nothing, and takes a first break at its head', () => {
    const text = applyOperations(paragraphsOf([]), [{ op: 'paragraph', after: null, paragraph: [A, 1], style: 'body' }])
    expect(texts(text)).toEqual([''])
  })

  it('ignores the languages of words, which the cut does not show', () => {
    expect(texts(applyOperations(paragraphsOf(HI), [{ op: 'languages', paragraph: [A, 1], language: 'de', marks: [] }]))).toEqual(['Hi '])
  })
})
