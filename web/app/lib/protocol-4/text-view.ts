// The text view of a composes window on its device (Taiga #1055, design skeleton §3.1, D3120): the window text, the
// queue of edits not answered yet drawn on top of it at once, one `replace_text` on its way at a time, the caret and the
// selection kept on ids. Events that come while an edit is on its way wait and are applied with its answer, so an edit
// leaves the queue by its answer, never by an event (D3132). A feature module of the session (D3117).
import type { CharId, NamedEvent, ReplaceText, TextEventBatch, User, Welcome, Written } from '../protocol-4.generated'
import { anchorIndex, drawnCharacters, drawnParagraphs, isUnanswered, sameDrawnId, Unplaceable, type DrawnCharacter, type DrawnParagraph, type UnansweredEdit, type WindowAnchor } from './drawn-text'
import { answeredIds, editWithPlaces, namesEditOf, placeAfterChange, removeAfterChange, withAnswered } from './edit-places'
import { Refused } from './framing'
import { locksOf, type PeopleState } from './people'
import type { DeviceLinkState } from './device-link'
import { backspace, caretStep, deleteForward, enter, mergedInto, touchesLock, typing, type Made, type Selection } from './text-edits'
import { applyOperations, charactersOf, indexOfId, OutOfStep, PARAGRAPH_BREAK, paragraphsOf, renamed, renamedId, type WindowCharacter, type WindowParagraph } from './window-text'
import type { WindowSocket } from './window-socket'
import { scalarsOf } from './text-units'

/** What the window says next to its caret about the text: an edit refused where someone holds the words (`user`;
 *  null for this device's own other window, which the device names by no one, D3120), the text loaded again after it
 *  went out of step, edits dropped as the socket went before they were answered, or a text that could not be loaded. */
export type TextNote = { kind: 'held'; user: User | null } | { kind: 'reloaded' } | { kind: 'dropped' } | { kind: 'stuck' }

/** The part of a window's state the text view keeps: what it draws. */
export interface TextViewState {
  /** The paragraphs drawn: the window text with every edit not answered yet on top. */
  paragraphs: DrawnParagraph[]
  /** Where the caret is, counted in drawn characters from the start of the text, paragraph breaks included. */
  caretAt: number
  /** Where the selection's other end is, counted as `caretAt`; the same as `caretAt` for no selection. */
  markAt: number
  /** Whether the text is loaded and can be typed in. */
  textReady: boolean
  note: TextNote | null
}

/** No text yet: the state before the first welcome. */
export function emptyTextView(): TextViewState {
  return { paragraphs: [], caretAt: 0, markAt: 0, textReady: false, note: null }
}

/** An event that came while an edit was on its way, kept to be applied with its answer. */
type WaitingEvent = { text: TextEventBatch } | { named: NamedEvent }

/** How often in a row the text is loaded again for being out of step before the window gives up. */
const RELOADS = 3
/** How often `paragraphs` is asked again because text events came while it was on its way. */
const LOADS = 3

/** The text view: keys in, `replace_text` and `look` out, protocol 4's `text` and `named` in, and what to draw. */
export class TextView {
  private windowText: WindowParagraph[] = []
  private windowCharacters: WindowCharacter[] = []
  private drawn: DrawnCharacter[] = []
  private queue: UnansweredEdit[] = []
  private sent: UnansweredEdit | null = null
  private waitingEvents: WaitingEvent[] = []
  private lookAfter = new Set<number>()
  private caret: WindowAnchor = null
  private mark: WindowAnchor = null
  private nextSeq = 1
  private socket: WindowSocket | null = null
  private maxText = 32767
  private loading = false
  private textWhileLoading = false
  private outOfStep = false
  private reloads = 0
  private lookWanted = false
  private selectionShown = false

  constructor(private state: TextViewState & PeopleState & DeviceLinkState) {}

  /** A welcome, the first or after connecting again: the edits not answered are gone with the old socket, and the text
   *  is loaded again, as the welcome carries none. */
  welcome(welcome: Welcome, socket: WindowSocket): void {
    this.socket = socket
    this.maxText = welcome.limits.max_text
    if (this.keepUnsent(this.sent)) this.state.note = { kind: 'dropped' }
    this.state.textReady = false
    socket.on('text', (batch) => this.onText(batch))
    socket.on('named', (named) => this.onNamed(named))
    void this.load(socket)
  }

  /** Text typed at the caret or over the selection; a line break in it makes a paragraph. */
  type(text: string): void {
    const parts = text.replace(/\r\n?|\n/g, PARAGRAPH_BREAK).split(PARAGRAPH_BREAK)
    for (const [i, part] of parts.entries()) {
      if (i > 0 && !this.make(enter)) return
      for (const piece of pieces(part, this.maxText)) {
        if (!this.make((drawn, selection, seq) => typing(drawn, selection, seq, piece))) return
      }
    }
  }

  enter(): void {
    this.make(enter)
  }

  backspace(): void {
    this.make(backspace)
  }

  deleteForward(): void {
    this.make(deleteForward)
  }

  /** The caret one step back or on; `extend` keeps the selection's other end where it is. */
  moveCaret(direction: -1 | 1, extend: boolean): void {
    if (this.state.textReady) this.placeCaret(caretStep(this.drawn, this.state.caretAt, direction), extend)
  }

  /** The caret at `at` drawn characters from the start; never before the first paragraph break. */
  placeCaret(at: number, extend: boolean): void {
    if (!this.state.textReady) return
    this.caret = this.drawn[this.typeable(at) - 1]?.id ?? null
    if (!extend) this.mark = this.caret
    this.state.note = null
    this.lookWanted = true
    this.redraw()
    this.pump()
  }

  /** `at`, kept within the drawn text and never before its first paragraph break, where nothing can be typed. */
  private typeable(at: number): number {
    return Math.max(Math.min(at, this.drawn.length), Math.min(1, this.drawn.length))
  }

  private canType(): boolean {
    return this.state.status === 'open' && this.state.textReady && this.drawn.length > 0
  }

  /** Makes, draws and queues an edit; false when it was refused or could not be made. */
  private make(edit: (drawn: DrawnCharacter[], selection: Selection, seq: number) => Made | null): boolean {
    if (!this.canType()) return false
    const made = edit(this.drawn, { caret: this.caret, mark: this.mark }, this.nextSeq)
    if (!made) return false
    const holder = locksOf(this.state).find((lock) => touchesLock(this.drawn, made.edit, lock.char_ranges))
    if (holder) {
      this.state.note = { kind: 'held', user: holder.user } // D3120: refused before it is drawn
      return false
    }
    this.nextSeq++
    this.state.note = null
    this.queued(made)
    this.mark = this.caret
    this.redraw()
    this.pump()
    return true
  }

  private queued(made: Made) {
    const last = this.queue.at(-1)
    const joined = last && last.seq !== this.sent?.seq ? mergedInto(last, made.edit, this.maxText) : null
    if (joined) {
      this.queue = joined.edit ? [...this.queue.slice(0, -1), joined.edit] : this.queue.slice(0, -1)
      this.caret = joined.anchor(made.caret)
      return
    }
    this.queue.push(made.edit)
    this.caret = made.caret
    if (made.look) this.lookAfter.add(made.edit.seq)
  }

  private async load(socket: WindowSocket) {
    this.loading = true
    let answer
    for (let tries = 1; ; tries++) {
      this.textWhileLoading = false
      try {
        answer = await socket.request('paragraphs', {})
      } catch (error) {
        if (socket !== this.socket || (error instanceof Refused && error.code === 'closed')) return // the next welcome loads it
        this.loading = false // refused on an open socket: nothing will load it by itself
        this.state.note = { kind: 'stuck' }
        return
      }
      if (socket !== this.socket) return
      // A text event that came meanwhile may be on top of the answer or under it; only a new answer tells (D3132).
      if (!this.textWhileLoading) break
      if (tries >= LOADS) {
        this.loading = false
        this.becomeOutOfStep() // never an answer that may be older than what it dropped: try again later, and say so
        this.state.note = { kind: 'reloaded' }
        this.pump()
        return
      }
    }
    this.loading = false
    this.windowText = paragraphsOf(answer.paragraphs)
    this.windowCharacters = charactersOf(this.windowText)
    this.outOfStep = false
    this.findPlaces()
    this.state.textReady = true
    this.redraw()
    this.pump()
  }

  /** The caret and the other end of the selection in the text just loaded: where they were, by id, else by where they
   *  were drawn, else at the end of the text. */
  private findPlaces() {
    const fallback = (anchor: WindowAnchor, at: number): WindowAnchor => {
      if (anchor !== null && isUnanswered(anchor) && this.queue.some((edit) => edit.seq === anchor.edit)) return anchor
      if (anchor !== null && !isUnanswered(anchor) && indexOfId(this.windowCharacters, anchor) >= 0) return anchor
      const index = this.state.textReady || at > 0 ? Math.min(at, this.windowCharacters.length) : this.windowCharacters.length
      return this.windowCharacters[index - 1]?.id ?? null
    }
    this.caret = fallback(this.caret, this.state.caretAt)
    this.mark = fallback(this.mark, this.state.markAt)
  }

  private onText(batch: TextEventBatch) {
    if (this.loading) this.textWhileLoading = true
    else if (this.sent) this.waitingEvents.push({ text: batch })
    else {
      this.applyText(batch)
      this.redraw()
      this.pump()
    }
  }

  private onNamed(named: NamedEvent) {
    if (this.loading) this.renameSelection(named) // the answer has real ids only (D3120): keep the caret by its name
    else if (this.sent) this.waitingEvents.push({ named })
    else {
      this.applyNamed(named)
      this.redraw()
      this.pump()
    }
  }

  private applyText(batch: TextEventBatch) {
    let next
    try {
      next = applyOperations(this.windowText, batch.operations)
    } catch (error) {
      if (error instanceof OutOfStep) return this.becomeOutOfStep()
      throw error
    }
    const before = this.windowCharacters
    const after = charactersOf(next)
    const place = (anchor: WindowAnchor) => placeAfterChange(before, after, anchor)
    this.caret = place(this.caret)
    this.mark = place(this.mark)
    this.queue = this.queue.flatMap((edit) => {
      if (edit.seq === this.sent?.seq) return [edit]
      const remove = edit.remove && removeAfterChange(before, after, edit.remove)
      if (edit.remove && !remove && edit.text === '') return []
      return [{ ...edit, after: place(edit.after), remove }]
    })
    this.windowText = next
    this.windowCharacters = after
    this.reloads = 0
  }

  private applyNamed(named: NamedEvent) {
    try {
      this.windowText = renamed(this.windowText, named)
    } catch (error) {
      if (error instanceof OutOfStep) return this.becomeOutOfStep()
      throw error
    }
    this.windowCharacters = charactersOf(this.windowText)
    this.renameSelection(named)
    this.queue = this.queue.map((edit) => editWithPlaces(edit, (anchor) => renamedAnchor(anchor, named)))
  }

  private renameSelection(named: NamedEvent) {
    this.caret = renamedAnchor(this.caret, named)
    this.mark = renamedAnchor(this.mark, named)
  }

  private becomeOutOfStep() {
    this.outOfStep = true
    this.state.textReady = false
  }

  /** The text again, after it went out of step: the edits not sent yet are dropped, and the window says so. */
  private reload() {
    const socket = this.socket
    if (!socket || this.loading) return
    if (this.reloads >= RELOADS) {
      this.state.note = { kind: 'stuck' }
      return
    }
    this.reloads++
    this.dropUnanswered()
    this.state.note = { kind: 'reloaded' }
    void this.load(socket)
  }

  /** The next edit goes once the one before is answered; with none left, the window says where its caret is, if it
   *  moved, so that the others see it where it is (Q8). */
  private pump() {
    if (this.sent || !this.socket || this.loading) return
    if (!this.outOfStep && !this.state.textReady) return
    if (this.outOfStep) return this.reload()
    const edit = this.queue[0]
    if (edit) void this.send(edit, this.socket)
    else if (this.lookWanted && this.state.status === 'open') {
      this.lookWanted = false
      void this.tellWhere(this.socket)
    }
  }

  private async send(edit: UnansweredEdit, socket: WindowSocket) {
    const params = wireEdit(edit)
    if (!params) {
      this.takeBack(edit) // it names a character with no id: an earlier answer was not matched
      this.redraw()
      return
    }
    this.sent = edit
    let written: Written
    try {
      written = await socket.request('replace_text', params)
    } catch (error) {
      if (socket === this.socket) this.refused(edit, error)
      return
    }
    if (socket === this.socket) this.answered(edit, written)
  }

  private answered(edit: UnansweredEdit, written: Written) {
    const cursor = this.applyWaitingEvents(written.cursor)
    this.sent = null
    this.queue = this.queue.filter((queued) => queued.seq !== edit.seq)
    if (!this.outOfStep) {
      const ids = answeredIds(this.windowCharacters, cursor, edit.text)
      if (ids) this.placesNamed(edit.seq, ids)
      else this.becomeOutOfStep()
    }
    if (this.lookAfter.delete(edit.seq)) this.lookWanted = true
    this.redraw()
    this.pump()
  }

  private refused(edit: UnansweredEdit, error: unknown) {
    const removed = this.removedIds(edit) // before the waiting events, which may delete some of them
    this.applyWaitingEvents(null)
    this.sent = null
    const code = error instanceof Refused ? error.code : 'internal'
    if (code === 'closed') {
      // Whether the device took it is not known: the next welcome's text shows. What was not sent yet stays.
      if (this.keepUnsent(edit)) this.state.note = { kind: 'dropped' }
      this.state.textReady = false
      this.redraw()
      return
    }
    if (code === 'locked' && error instanceof Refused) {
      this.takeBack(edit, removed) // D3120: the race, when the lock reached the window after the keystroke was drawn
      this.state.note = { kind: 'held', user: error.heldBy }
    } else this.becomeOutOfStep() // `not_found` and the rest: the window's ids are wrong, so it asks for the text
    this.redraw()
    this.pump()
  }

  /** The events that waited for the answer, applied in order; `cursor` comes back renamed by any `named` among them,
   *  as the device works out the answer before it is sent. */
  private applyWaitingEvents(cursor: CharId | null): CharId | null {
    let renamed = cursor
    for (const event of this.waitingEvents) {
      if ('text' in event) this.applyText(event.text)
      else {
        this.applyNamed(event.named)
        if (renamed) renamed = renamedChar(renamed, event.named)
      }
    }
    this.waitingEvents = []
    return renamed
  }

  private placesNamed(seq: number, ids: CharId[]) {
    const named = (anchor: WindowAnchor) => withAnswered(anchor, seq, ids)
    this.caret = named(this.caret)
    this.mark = named(this.mark)
    this.queue = this.queue.map((edit) => editWithPlaces(edit, named))
  }

  /** `edit` taken back after a refusal, with the edits queued behind it at that place: those that name its characters
   *  or a dropped one's, that go where it went, or into what it removed (D3120). */
  private takeBack(edit: UnansweredEdit, removed = this.removedIds(edit)) {
    const dropped = new Set([edit.seq])
    const inRemoved = (anchor: WindowAnchor) => anchor !== null && !isUnanswered(anchor) && removed.has(idKey(anchor))
    const behind = (anchor: WindowAnchor) => namesEditOf(anchor, dropped) || inRemoved(anchor)
    this.queue = this.queue.filter((queued) => {
      if (queued.seq === edit.seq) return false
      const atThatPlace =
        behind(queued.after) || (queued.remove !== null && (behind(queued.remove.from) || behind(queued.remove.to))) || sameDrawnId(queued.after, edit.after)
      if (atThatPlace) dropped.add(queued.seq)
      return !atThatPlace
    })
    if (behind(this.caret)) this.caret = edit.after
    if (behind(this.mark)) this.mark = this.caret
  }

  /** The characters of the window text that `edit` removes, by id; none when it removes nothing, or names a character
   *  the window text does not have. */
  private removedIds(edit: UnansweredEdit): Set<string> {
    const remove = edit.remove
    if (!remove || isUnanswered(remove.from) || isUnanswered(remove.to)) return new Set()
    const from = indexOfId(this.windowCharacters, remove.from)
    const to = indexOfId(this.windowCharacters, remove.to)
    if (from < 0 || to < from) return new Set()
    return new Set(this.windowCharacters.slice(from, to + 1).map((c) => idKey(c.id)))
  }

  /** After a lost socket: the edit that was on its way is dropped, as whether the device took it is not known, and so
   *  is every edit that names one of its characters or a provisional id, which the new window cannot name (D3120). The
   *  others stay, to be sent once the text is loaded again. True when anything was dropped. */
  private keepUnsent(lost: UnansweredEdit | null): boolean {
    const dropped = new Set(lost ? [lost.seq] : [])
    const before = this.queue.length
    this.queue = this.queue.filter((edit) => {
      const places = [edit.after, edit.remove?.from ?? null, edit.remove?.to ?? null]
      const keeps = !dropped.has(edit.seq) && places.every((place) => place === null || (!isUnanswered(place) && !place[0].startsWith('~')))
      if (!keeps) dropped.add(edit.seq)
      return keeps
    })
    this.sent = null
    this.waitingEvents = []
    this.lookAfter.clear()
    return this.queue.length < before
  }

  private dropUnanswered() {
    this.queue = []
    this.sent = null
    this.waitingEvents = []
    this.lookAfter.clear()
  }

  /** What is drawn: the window text with the queue on top; an edit that lost its place is taken back first. */
  private redraw() {
    for (;;) {
      try {
        this.drawn = drawnCharacters(this.windowCharacters, this.queue)
        break
      } catch (error) {
        const lost = error instanceof Unplaceable ? this.queue.find((edit) => edit.seq === error.seq) : undefined
        if (!lost) throw error
        this.takeBack(lost)
      }
    }
    const s = this.state
    s.paragraphs = drawnParagraphs(this.drawn)
    s.caretAt = this.drawnAt(this.caret, s.caretAt, (anchor) => (this.caret = anchor))
    s.markAt = this.drawnAt(this.mark, s.markAt, (anchor) => (this.mark = anchor))
  }

  /** Where `anchor` is drawn; one that is not drawn goes to where it was last drawn, as near as the text allows. */
  private drawnAt(anchor: WindowAnchor, last: number, moved: (anchor: WindowAnchor) => void): number {
    const at = anchorIndex(this.drawn, anchor)
    if (at >= 0 && (at > 0 || this.drawn.length === 0)) return at
    const kept = this.typeable(last)
    moved(this.drawn[kept - 1]?.id ?? null)
    return kept
  }

  /** `look` with the caret, and `presence` with the selection when there is one or was one, once they have ids. */
  private async tellWhere(socket: WindowSocket) {
    const caret = this.caret
    if (caret === null || isUnanswered(caret)) return
    try {
      await socket.request('look', { at: caret })
      const selected = this.selectedRange()
      if (selected || this.selectionShown) {
        this.selectionShown = selected !== null
        await socket.request('presence', { regions: selected ? [{ text: selected }] : [] })
      }
    } catch {
      // where the caret is only matters to the others; a lost socket or refusal changes nothing drawn here
    }
  }

  private selectedRange(): { from: CharId; to: CharId } | null {
    const from = Math.min(this.state.caretAt, this.state.markAt)
    const to = Math.max(this.state.caretAt, this.state.markAt)
    const first = this.drawn[from]?.id
    const last = this.drawn[to - 1]?.id
    if (from === to || !first || !last || isUnanswered(first) || isUnanswered(last)) return null
    return { from: first, to: last }
  }
}

/** `edit` as protocol 4's `replace_text`; null when it names a character with no id. */
function wireEdit(edit: UnansweredEdit): ReplaceText | null {
  const { after, remove } = edit
  if (after !== null && isUnanswered(after)) return null
  if (!remove) return { after, text: edit.text }
  const { from, to } = remove
  if (isUnanswered(from) || isUnanswered(to)) return null
  return { after, remove: { from, to }, text: edit.text }
}

/** `id` renamed by `named`, or itself when `named` does not name it. */
function renamedChar(id: CharId, named: NamedEvent): CharId {
  try {
    return renamedId(id, named)
  } catch (error) {
    if (error instanceof OutOfStep) return id // a provisional id `named` does not name: it falls back to where it was drawn
    throw error
  }
}

function renamedAnchor(anchor: WindowAnchor, named: NamedEvent): WindowAnchor {
  return anchor === null || isUnanswered(anchor) ? anchor : renamedChar(anchor, named)
}

/** `text` cut into pieces of at most `max` characters, as no request may carry more. */
function pieces(text: string, max: number): string[] {
  const scalars = scalarsOf(text)
  const cut: string[] = []
  for (let at = 0; at < scalars.length; at += max) cut.push(scalars.slice(at, at + max).join(''))
  return cut
}

function idKey(id: CharId): string {
  return `${id[0]}:${id[1]}`
}
