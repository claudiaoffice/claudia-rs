// The presentation as it was when the show started (D341): a copy of the slides, their objects, notes and planned
// times, and of the styles, shapes and pictures they are drawn from. The show runs on it and on nothing else, so a
// colleague's edit changes nothing on the screen in front of the audience; the presenter view says how many steps the
// document has taken since, and offers to take them in between slides.
import type { ShowSlide } from './show'
import type { ShapeDef, SlideInfo, SlideObject, SlideSession, SlideState } from './slide-session'
import type { ImageAsset } from './images'
import type { StyleDef, StyleModel } from './objects'
import type { ContentsEntry } from './contents'
import type { Shown } from './references'

export interface FrozenDeck {
  /** The revision the copy was taken at, `null` for a document that has none yet. */
  revision: string | null
  slides: SlideInfo[]
  /** What is drawn for each slide, back to front: what its layout shows beneath it, then its own objects (D1546). */
  objects: Record<string, SlideObject[]>
  notes: Record<string, string>
  times: Record<string, number>
  styles: Record<string, StyleDef>
  shapes: Record<string, ShapeDef>
  images: Record<string, ImageAsset>
  styleModel: StyleModel | null
  /** What is drawn before the words of an object (a list marker, a slide title's number) and how far they move in,
   *  by object id (E9.21, E9.22); absent in a copy from before lists. */
  marks?: Record<string, { marker: string; indent: number }>
  /** The lines of each agenda, by object id (E9.31); absent in a copy from before agendas. */
  agendas?: Record<string, ContentsEntry[]>
  /** What the references in the words of each object read as, by object id (step H). */
  referenced?: Record<string, Shown[]>
}

type DeckSource = Pick<SlideSession, 'state' | 'paintedObjects' | 'notesOf' | 'secondsOf'> & Partial<Pick<SlideSession, 'markOf' | 'agendaOf'>>

/** Copy what the show draws from out of the session. A JSON round trip, because the session's state is reactive and a
 * reactive object is a view of the live one, not a copy. */
export function freeze(session: DeckSource): FrozenDeck {
  return deckOf(session, <T>(value: T): T => JSON.parse(JSON.stringify(value ?? null)) as T)
}

/** The deck as it is now, not a copy: what the editor's thumbnails of the slides draw (UX-132), so that they follow every
 * edit. Read it inside a `computed`, which follows what it reads. */
export function liveDeck(session: DeckSource): FrozenDeck {
  return deckOf(session, <T>(value: T): T => value ?? (null as T))
}

function deckOf(session: DeckSource, copy: <T>(value: T) => T): FrozenDeck {
  const s: SlideState = session.state
  const objects: Record<string, SlideObject[]> = {}
  const notes: Record<string, string> = {}
  const times: Record<string, number> = {}
  const marks: Record<string, { marker: string; indent: number }> = {}
  const agendas: Record<string, ContentsEntry[]> = {}
  for (const slide of s.slides) {
    objects[slide.id] = copy(session.paintedObjects(slide.id)) // what lies under the slide first (D1546)
    for (const o of objects[slide.id]!) {
      const mark = session.markOf?.(o.id)
      if (mark) marks[o.id] = mark
      const agenda = session.agendaOf?.(o.id)
      if (agenda) agendas[o.id] = copy(agenda)
    }
    const note = session.notesOf(slide.id)
    if (note) notes[slide.id] = note
    const seconds = session.secondsOf(slide.id)
    if (seconds !== null) times[slide.id] = seconds
  }
  return {
    revision: s.revision ?? null,
    slides: copy(s.slides),
    objects,
    notes,
    times,
    styles: copy(s.styles),
    shapes: copy(s.shapes),
    images: copy(s.images),
    styleModel: copy(s.styleModel),
    marks,
    agendas,
    referenced: copy(s.referenced ?? {}),
  }
}

/** The slides of a frozen deck as the show counts them. */
export function showSlides(deck: FrozenDeck): ShowSlide[] {
  return deck.slides.map((slide) => ({ id: slide.id, seconds: deck.times[slide.id] ?? null, notes: deck.notes[slide.id] ?? '' }))
}
