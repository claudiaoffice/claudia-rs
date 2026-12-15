import { describe, expect, it } from 'vitest'
import { freeze, liveDeck, showSlides } from '~/lib/frozen'

// The pieces of a session the show reads: only these are looked at, so a plain object stands in for it.
function fake() {
  const state: any = {
    revision: 'main:7',
    slides: [{ id: 's1', objects: 1 }, { id: 's2', objects: 0 }],
    order: { s1: ['a'], s2: [] },
    objects: { a: { id: 'a', kind: 'text', anchor: { kind: 'slide', holder: 's1', x: 1, y: 2 } } },
    styles: { 'body-text': { id: 'body-text' } },
    shapes: {},
    images: {},
    styleModel: { facets: {} },
    notes: { s1: 'first' },
    times: { s2: 90 },
  }
  const session: any = {
    state,
    slideObjects: (slide: string) => state.order[slide].map((id: string) => state.objects[id]),
    paintedObjects: (slide: string) => [...(slide === 's1' ? [{ id: 'footer', kind: 'text', anchor: { kind: 'slide', holder: 'l1', x: 0, y: 780 } }] : []), ...state.order[slide].map((id: string) => state.objects[id])],
    notesOf: (slide: string) => state.notes[slide] ?? '',
    secondsOf: (slide: string) => state.times[slide] ?? null,
  }
  return { session, state }
}

describe('the deck as it was when the show started (D341)', () => {
  it('holds the slides with their notes, times and objects', () => {
    const { session } = fake()
    const deck = freeze(session)
    expect(deck.revision).toBe('main:7')
    expect(showSlides(deck)).toEqual([
      { id: 's1', seconds: null, notes: 'first' },
      { id: 's2', seconds: 90, notes: '' },
    ])
    expect(deck.objects.s1!.map((o) => o.id)).toEqual(['footer', 'a']) // what lies under the slide first (D1546)
    expect(deck.objects.s2).toEqual([])
  })
  it('does not change when the document does', () => {
    const { session, state } = fake()
    const deck = freeze(session)
    state.objects.a.anchor.x = 999
    state.notes.s1 = 'rewritten'
    state.styles['body-text'].id = 'other'
    state.slides.push({ id: 's3', objects: 0 })
    expect(deck.objects.s1![1]!.anchor.x).toBe(1)
    expect(showSlides(deck)[0]!.notes).toBe('first')
    expect(deck.styles['body-text']!.id).toBe('body-text')
    expect(deck.slides).toHaveLength(2)
  })
})

describe('the deck as it is now, for the thumbnails of the editor (UX-132)', () => {
  it('draws the same as a copy, and follows the document', () => {
    const { session, state } = fake()
    const live = liveDeck(session)
    expect(live.objects.s1!.map((o) => o.id)).toEqual(freeze(session).objects.s1!.map((o) => o.id))
    state.objects.a.anchor.x = 999
    expect(live.objects.s1![1]!.anchor.x).toBe(999)
  })
})
