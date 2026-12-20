import { describe, expect, it } from 'vitest'
import { emptyPeople, type PeopleState } from '~/lib/protocol-4/people'
import { markSourcesOf } from '~/lib/protocol-4/mark-sources'

const A = 'a000000000000001'
const ANA = { id: 1, user: 'Ana', role: 'owner' as const, color: '#e6194b' }
const RANGE = { from: [A, 2] as [string, number], to: [A, 4] as [string, number] }

function state(told: Partial<PeopleState>): PeopleState {
  return { ...emptyPeople(), people: [{ id: 7, user: 'Ben', color: '#3cb44b' }, { id: 2, user: 'Ana', color: '#4363d8' }], ...told }
}

describe('what the window marks, read from what the device told it (Taiga #1056)', () => {
  it('names a preview of this device\'s other window as one\'s own, in that window\'s colour', () => {
    const preview = { id: '~1', user: 'Ana', own_window: true, after: null, char_range: RANGE, text: 'x', caret: 1 }
    expect(markSourcesOf(state({ previews: [preview] }), ANA).previews).toEqual([{ ...preview, holder: { kind: 'own', color: '#4363d8' } }])
  })

  it('names a preview by another person with their name and colour, and one of no known name as theirs', () => {
    const preview = { id: 'p', user: 'Ben', own_window: false, after: null, char_range: RANGE, text: 'x', caret: 1 }
    const unknown = { ...preview, id: 'q', user: null }
    const read = markSourcesOf(state({ previews: [preview, unknown] }), ANA).previews
    expect(read.map((p) => p.holder)).toEqual([
      { kind: 'person', user: 'Ben', color: '#3cb44b' },
      { kind: 'person', user: null, color: 'var(--muted)' },
    ])
  })

  it('takes a peer\'s locked presence as theirs, even under this window\'s own name, as only own_window says otherwise', () => {
    const presence = { Ana: { regions: [{ text: RANGE }], locked: true }, Ben: { regions: [{ text: RANGE }], locked: true } }
    expect(markSourcesOf(state({ presence }), ANA).held).toEqual([
      { holder: { kind: 'person', user: 'Ana', color: '#4363d8' }, char_range: RANGE },
      { holder: { kind: 'person', user: 'Ben', color: '#3cb44b' }, char_range: RANGE },
    ])
  })

  it('falls back to this window\'s colour for its other window, and to grey for someone not in the list', () => {
    const held = [{ id: '~1', user: 'Ana', own_window: true, after: null, char_range: RANGE }]
    const presence = { Cleo: { regions: [{ text: RANGE }], locked: true } }
    const read = markSourcesOf({ ...emptyPeople(), held, presence }, ANA)
    expect(read.held.map((h) => h.holder.color)).toEqual(['#e6194b', 'var(--muted)'])
  })

  it('reads the held words, carets and selections of the device\'s other windows', () => {
    const held = [
      { id: '~1', user: 'Ana', own_window: true, after: [A, 1] as [string, number], char_range: RANGE },
      { id: '~2', user: 'Ana', own_window: true, after: [A, 9] as [string, number], char_range: null },
    ]
    const places = [
      { id: '2', user: 'Ana', own_window: true, caret: { after: [A, 3] as [string, number] }, selection: RANGE },
      { id: '3', user: null, own_window: false, caret: { after: [A, 4] as [string, number] }, selection: null },
    ]
    const read = markSourcesOf(state({ held, places }), ANA)
    const own = { kind: 'own', color: '#4363d8' }
    expect(read.held).toEqual([{ holder: own, char_range: RANGE }])
    expect(read.carets).toEqual([
      { key: '2', holder: own, after: [A, 3] },
      { key: '3', holder: { kind: 'person', user: null, color: 'var(--muted)' }, after: [A, 4] },
    ])
    expect(read.selections).toEqual([{ holder: own, char_range: RANGE }])
  })
})
