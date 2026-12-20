import { describe, expect, it } from 'vitest'
import type { DrawnParagraph } from '~/lib/protocol-4/drawn-text'
import { windowMarks, type MarkSources } from '~/lib/protocol-4/window-marks'

const A = 'a000000000000001'
/** "¶The quick" and "¶Far": the first break at 0, T at 1 … k at 9, the second break at 10, F at 11, a 12, r 13. */
const DRAWN: DrawnParagraph[] = [
  { id: [A, 0], characters: [...'The quick'].map((ch, k) => ({ id: [A, 1 + k] as [string, number], ch })) },
  { id: [A, 20], characters: [...'Far'].map((ch, k) => ({ id: [A, 21 + k] as [string, number], ch })) },
]
const NONE: MarkSources = { held: [], previews: [], carets: [], selections: [], pending: [] }
const ANA = { user: 'Ana', color: '#e6194b' }

describe('the marks a window draws over its text', () => {
  it('marks held words by drawn place, with who holds them', () => {
    const marks = windowMarks(DRAWN, { ...NONE, held: [{ by: { kind: 'user', ...ANA }, char_range: { from: [A, 5], to: [A, 9] } }] })
    expect(marks.held).toEqual([{ from: 5, to: 9, by: { kind: 'user', ...ANA } }])
  })

  it('marks nothing for held words whose ends it does not draw', () => {
    const marks = windowMarks(DRAWN, { ...NONE, held: [{ by: { kind: 'own', color: '#fff' }, char_range: { from: [A, 5], to: ['b', 1] } }] })
    expect(marks.held).toEqual([])
  })

  it('draws a preview in place of the held words, its caret in UTF-16 units', () => {
    const marks = windowMarks(DRAWN, {
      ...NONE,
      previews: [{ id: 'p', by: { kind: 'own', color: '#e6194b' }, after: [A, 4], char_range: { from: [A, 5], to: [A, 9] }, text: '😀quick', caret: 2 }],
    })
    expect(marks.previews).toEqual([{ key: 'p', at: 5, replaced: 5, text: '😀quick', caret: 3, by: { kind: 'own', color: '#e6194b' } }])
  })

  it('places a preview whose held words were all deleted right after its character', () => {
    const marks = windowMarks(DRAWN, { ...NONE, previews: [{ id: 'p', by: { kind: 'user', ...ANA }, after: [A, 20], char_range: null, text: 'x', caret: 1 }] })
    expect(marks.previews).toMatchObject([{ at: 11, replaced: 0, text: 'x', caret: 1 }])
  })

  it('places a preview at the head at the start of the first paragraph', () => {
    const marks = windowMarks(DRAWN, { ...NONE, previews: [{ id: 'p', by: { kind: 'user', ...ANA }, after: null, char_range: null, text: 'x', caret: 0 }] })
    expect(marks.previews).toMatchObject([{ at: 1, replaced: 0 }])
  })

  it('draws the real text for a preview whose words it does not draw', () => {
    const lost = { id: 'p', by: { kind: 'user' as const, ...ANA }, text: 'x', caret: 0 }
    const marks = windowMarks(DRAWN, {
      ...NONE,
      previews: [
        { ...lost, after: [A, 4], char_range: { from: ['b', 1], to: [A, 9] } },
        { ...lost, after: ['b', 1], char_range: null },
        { ...lost, after: [A, 4], char_range: { from: [A, 9], to: [A, 5] } },
      ],
    })
    expect(marks.previews).toEqual([])
  })

  it('puts a caret right after its character, a break included', () => {
    const marks = windowMarks(DRAWN, {
      ...NONE,
      carets: [
        { key: 'Ana', by: { kind: 'user', ...ANA }, after: [A, 3] },
        { key: 'own', by: { kind: 'own', color: '#fff' }, after: [A, 20] },
        { key: 'gone', by: { kind: 'own', color: '#fff' }, after: ['b', 1] },
      ],
    })
    expect(marks.carets).toEqual([
      { key: 'Ana', at: 4, by: { kind: 'user', ...ANA } },
      { key: 'own', at: 11, by: { kind: 'own', color: '#fff' } },
    ])
  })

  it('puts a caret at the head of the text at the start of the first paragraph', () => {
    const marks = windowMarks(DRAWN, { ...NONE, carets: [{ key: 'Ana', by: { kind: 'user', ...ANA }, after: null }] })
    expect(marks.carets).toEqual([{ key: 'Ana', at: 1, by: { kind: 'user', ...ANA } }])
  })

  it('marks someone else\'s selection by drawn place, and none it does not draw', () => {
    const marks = windowMarks(DRAWN, {
      ...NONE,
      selections: [
        { by: { kind: 'user', ...ANA }, char_range: { from: [A, 2], to: [A, 3] } },
        { by: { kind: 'user', ...ANA }, char_range: { from: ['b', 1], to: [A, 3] } },
      ],
    })
    expect(marks.selections).toEqual([{ from: 2, to: 3, by: { kind: 'user', ...ANA } }])
  })

  it('shows the preview\'s caret, not the same window\'s caret beside or inside the words it replaces', () => {
    const own = { kind: 'own' as const, color: '#fff' }
    const marks = windowMarks(DRAWN, {
      ...NONE,
      previews: [{ id: '~1', by: own, after: [A, 4], char_range: { from: [A, 5], to: [A, 9] }, text: 'quick', caret: 5 }],
      carets: [
        { key: 'at end', by: own, after: [A, 9] },
        { key: 'before', by: own, after: [A, 4] },
        { key: 'elsewhere', by: own, after: [A, 21] },
        { key: 'Ana', by: { kind: 'user', ...ANA }, after: [A, 9] },
      ],
    })
    expect(marks.carets.map((c) => c.key)).toEqual(['elsewhere', 'Ana'])
  })

  it('marks the words of a pending step by drawn place, with whose words it waits for', () => {
    const marks = windowMarks(DRAWN, { ...NONE, pending: [{ by: { kind: 'user', ...ANA }, char_range: { from: [A, 21], to: [A, 23] } }] })
    expect(marks.pending).toEqual([{ from: 11, to: 13, by: { kind: 'user', ...ANA } }])
  })
})
