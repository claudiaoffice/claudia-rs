// The session of a composes window on a `claudia` device, on protocol 4 (Taiga #1048): a document window's session
// (`device-document-session.ts`) with the text. The protocol 3 sessions (`base-session.ts` and the apps') are not this; they
// stay as they are until their parts move.
import { reactive } from 'vue'
import type { Pos } from '../paragraphs'
import type { StyleView } from '../style-css'
import type { ComposesWindowSession } from '../window-session'
import type { TextState } from '../window-state'
import { COMPOSES_NOT_BUILT_COMMANDS, COMPOSES_SILENT_READS, type NotBuiltInComposes } from './composes-not-built'
import { BODY_TEXT, composesWindowState } from './composes-window-state'
import { DeviceDocumentSession, emptyDocumentWindow, type DeviceSessionOptions, type DocumentWindowState, type WindowParts } from './device-document-session'
import { answerNotBuilt } from './not-built'
import { ParagraphPlaces } from './paragraph-places'
import { emptyTextView, TextView, type TextViewState } from './text-view'
import type { WindowSocket } from './window-socket'

/** Everything a composes window's session keeps: a document window's, and the text. */
export interface ComposesWindowState extends DocumentWindowState, TextViewState {
  app: 'composes'
}

/** The menu actions of the window itself: its two views of the text, and the files for other programs, whose formats are all
 *  of texts. */
const COMPOSES_ACTIONS = ['view.page', 'file.manage.export'] as const

/** A document window's session, with the members that only the tables of composes answer for. */
const DocumentSession = DeviceDocumentSession as abstract new (
  ...parts: ConstructorParameters<typeof DeviceDocumentSession<ComposesWindowState, TextState>>
) => DeviceDocumentSession<ComposesWindowState, TextState> & NotBuiltInComposes

/** The session of a composes window on its device: a document window's, with its text (D3305). */
export class DeviceComposesSession extends DocumentSession implements ComposesWindowSession {
  private text: TextView
  private places: ParagraphPlaces

  constructor(makeSocket: () => WindowSocket, options: DeviceSessionOptions = {}) {
    const device: ComposesWindowState = reactive({ ...emptyDocumentWindow('composes'), ...emptyTextView() })
    const places = new ParagraphPlaces()
    const text = new TextView(device, { sleep: options.sleep, renames: places })
    const parts: WindowParts<ComposesWindowState, TextState> = { device, state: composesWindowState(device, places, options.host ?? ''), features: [text], actions: COMPOSES_ACTIONS }
    super(parts, makeSocket, options)
    answerNotBuilt(this, COMPOSES_NOT_BUILT_COMMANDS, COMPOSES_SILENT_READS)
    this.text = text
    this.places = places
  }

  protected override allSent(): Promise<boolean> {
    return this.text.allSent()
  }

  protected override shownText(): string {
    return this.text.allDrawn().map((p) => p.characters.map((c) => c.ch).join('')).join('\n')
  }

  protected override dropUnsent(): void {
    this.text.dropUnanswered()
  }

  setSelection(anchor: Pos, focus: Pos = anchor): void {
    if (!this.state.paragraphs.length) return
    const markAt = this.places.charactersBefore(anchor)
    const caretAt = this.places.charactersBefore(focus)
    if (markAt !== null && caretAt !== null) this.text.select(markAt, caretAt)
  }

  range(): [Pos, Pos] | null {
    const selection = this.state.selection
    if (!selection) return null
    const { anchor, focus } = selection
    return this.device.markAt <= this.device.caretAt ? [anchor, focus] : [focus, anchor]
  }

  isCollapsed(): boolean {
    return this.device.markAt === this.device.caretAt
  }

  selectedText(): string {
    const range = this.range()
    if (!range) return ''
    const [from, to] = range
    const paragraphs = this.state.paragraphs
    const first = paragraphs.findIndex((p) => p.id === from.paragraph)
    const last = paragraphs.findIndex((p) => p.id === to.paragraph)
    return paragraphs
      .slice(first, last + 1)
      .map((p, k) => p.text.slice(k === 0 ? from.offset : 0, first + k === last ? to.offset : undefined))
      .join('\n')
  }

  type(text: string): void {
    if (this.refused()) return
    this.text.type(withoutPlaceholders(text))
  }

  newline(): undefined {
    if (this.refused()) return
    this.text.enter()
  }

  paste(text: string): void {
    this.type(text)
  }

  replaceSelection(text: string): undefined {
    if (this.refused()) return
    if (text) this.type(text)
    else if (!this.isCollapsed()) this.text.backspace()
  }

  cut(): string {
    if (this.refused()) return ''
    const text = this.selectedText()
    if (text) this.text.backspace()
    return text
  }

  deleteBackward(word = false): void {
    if (this.refused()) return
    this.text.backspace(word)
  }

  deleteForward(word = false): void {
    if (this.refused()) return
    this.text.deleteForward(word)
  }

  currentStyle(): string {
    return BODY_TEXT
  }

  styleView(id: string): StyleView | undefined {
    return this.state.styles[id]
  }
}

/** `text` without U+FFFC, which stands for a reference or an object in the text the window draws, and for nothing when
 *  it is typed or pasted. */
const withoutPlaceholders = (text: string) => text.replaceAll('\uFFFC', '')
