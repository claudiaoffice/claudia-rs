// A model of a device's text for the text view's properties (Taiga #1055): every character it ever held, deleted ones
// kept as tombstones (D3031), so that an edit may name a character someone else deleted, as on a real device. It answers
// `replace_text` with the events a window would get and the cursor, and makes others' changes. No lock sessions: every
// id it gives is real at once, which is all the queue needs.
import type { CharId, ReplaceText, TextEvent, TextParagraph } from '~/lib/protocol-4.generated'

const BREAK = ' '

interface ModelCharacter {
  id: CharId
  ch: string
  deleted: boolean
}

const same = (a: CharId, b: CharId) => a[0] === b[0] && a[1] === b[1]

/** A device's text, with what it sends a window for each change. */
export class ModelDevice {
  private characters: ModelCharacter[] = []
  private counters: Record<string, number> = {}

  constructor(text: string) {
    for (const ch of text) this.characters.push({ id: this.next('a'), ch, deleted: false })
  }

  /** What the window should show: the visible characters, breaks included. */
  visible(): string {
    return this.shown()
      .map((c) => c.ch)
      .join('')
  }

  /** The text as `paragraphs` answers it. */
  paragraphs(): TextParagraph[] {
    const paragraphs: TextParagraph[] = []
    for (const c of this.shown()) {
      if (c.ch === BREAK) paragraphs.push({ id: c.id, style: 'body', chunks: [] })
      else paragraphs.at(-1)?.chunks.push({ series: c.id[0], start: c.id[1], text: c.ch, author: null, via: null })
    }
    return paragraphs
  }

  /** The window's edit: its text events and its answer's cursor. */
  replaceText(edit: ReplaceText): { operations: TextEvent[]; cursor: CharId | null } {
    const operations: TextEvent[] = []
    if (edit.remove) operations.push(...this.remove(edit.remove.from, edit.remove.to))
    let after = edit.after
    for (const ch of edit.text) {
      const [operation, id] = this.insert(after, ch, 'w')
      operations.push(operation)
      after = id
    }
    return { operations, cursor: after }
  }

  /** Someone else types `ch` after the visible character at `index` (from 0, the first break). */
  othersInsert(index: number, ch: string): TextEvent[] {
    const shown = this.shown()
    const at = shown[Math.min(index, shown.length - 1)]
    return at ? [this.insert(at.id, ch, 'b')[0]] : []
  }

  /** Someone else deletes the visible character at `index`; never the first break. */
  othersDelete(index: number): TextEvent[] {
    const shown = this.shown()
    const c = shown[index]
    if (!c || index === 0) return []
    return this.remove(c.id, c.id)
  }

  private shown(): ModelCharacter[] {
    return this.characters.filter((c) => !c.deleted)
  }

  private insert(after: CharId | null, ch: string, series: string): [TextEvent, CharId] {
    const at = after === null ? 0 : this.characters.findIndex((c) => same(c.id, after)) + 1
    const id = this.next(series)
    this.characters.splice(at, 0, { id, ch, deleted: false })
    const before = this.characters.slice(0, at).findLast((c) => !c.deleted)?.id ?? null
    if (ch === BREAK) return [{ op: 'paragraph', after: before, paragraph: id, style: 'body' }, id]
    return [{ op: 'insert', after: before, chunk: { series: id[0], start: id[1], text: ch, author: null, via: null } }, id]
  }

  private remove(from: CharId, to: CharId): TextEvent[] {
    const first = this.characters.findIndex((c) => same(c.id, from))
    const last = this.characters.findIndex((c) => same(c.id, to))
    const gone = this.characters.slice(first, last + 1).filter((c) => !c.deleted)
    for (const c of gone) c.deleted = true
    return gone.length ? [{ op: 'delete', char_ranges: gone.map((c) => ({ from: c.id, to: c.id })) }] : []
  }

  private next(series: string): CharId {
    this.counters[series] = (this.counters[series] ?? 0) + 1
    return [series, this.counters[series]]
  }
}
