// The session of a composes window on a `claudia` device, on protocol 4 (Taiga #1048): the feature modules over one
// reactive state. The protocol 3 sessions (`base-session.ts` and the apps') are not this; they stay as they are until
// their parts move.
import { reactive } from 'vue'
import type { Region, Role, Welcome } from '../protocol-4.generated'
import { languageNow, onLanguageChange, translate as t } from '../i18n'
import { lookOnlyWords } from '../fits/conditions'
import type { Pos } from '../paragraphs'
import type { StyleView } from '../style-css'
import type { AccountActions, ComposesWindowSession, LostFileActions } from '../window-session'
import type { Notice, NoticeAction, TextState } from '../window-state'
import { BODY_TEXT, composesWindowState } from './composes-window-state'
import { BUILT_ACTIONS, NotBuiltSession } from './not-built'
import { ParagraphPlaces } from './paragraph-places'
import { emptyOtherDevices, OtherDevices, type OtherDevicesState } from './other-devices'
import { emptyPeople, People, type PeopleState } from './people'
import { DeviceLink, type DeviceLinkOptions, type DeviceLinkState } from './device-link'
import { DeviceOfficeFiles } from './office-files'
import { emptyHistoryLog, HistoryLog, type HistoryLogState } from './history-log'
import { emptyTextView, TextView, type TextViewState } from './text-view'
import { Invitations, noInvitations, type DevicePeople, type InvitationsState } from './invitations'
import { emptyPendingSteps, PendingSteps, type PendingStepsState } from './pending-steps'
import { Refused } from './framing'
import { WindowClosed, type WindowSocket } from './window-socket'

/** A part of the window that keeps what it needs from each welcome and listens on each new socket: people, other
 *  devices, the text view and the history are, and the session may be given more. */
export interface WindowFeature {
  welcome(welcome: Welcome, socket: WindowSocket): void
}

/** Who this window is, as the welcome says. */
export interface Me {
  id: number
  user: string
  role: Role
  color: string
}

/** Everything a device session keeps: the parts of each module, and who it is. The window draws from the state worked
 *  out of it (`composes-window-state.ts`). */
export interface ComposesWindowState extends DeviceLinkState, PeopleState, OtherDevicesState, TextViewState, PendingStepsState, HistoryLogState, InvitationsState {
  app: 'composes'
  /** The document's id. */
  doc: string
  /** What the document is called; empty when it has no name (D3097). */
  name: string
  me: Me | null
  branch: string
  version: string
  /** This window's hello made the document. */
  created: boolean
}

function initialState(): ComposesWindowState {
  return {
    app: 'composes',
    status: 'connecting',
    error: '',
    fileLost: null,
    doc: '',
    name: '',
    me: null,
    branch: '',
    version: '',
    created: false,
    ...emptyPeople(),
    ...emptyOtherDevices(),
    ...emptyTextView(),
    ...emptyPendingSteps(),
    ...emptyHistoryLog(),
    ...noInvitations(),
  }
}

/** The session of a composes window on its device: it composes the device link, people and other devices (and the
 *  features it is given) over one reactive state (D3117), and gives the window's components what they ask for. */
export class DeviceComposesSession extends NotBuiltSession implements ComposesWindowSession {
  /** What the features keep, as protocol 4 says it. */
  readonly device: ComposesWindowState = reactive(initialState())
  /** What the window's components draw. */
  readonly state: TextState
  readonly builtActions = BUILT_ACTIONS
  readonly fonts = null // the text is drawn with the page's own fonts
  readonly account: AccountActions
  readonly invitations: DevicePeople
  readonly officeFiles = new DeviceOfficeFiles({
    socket: () => this.needOpenSocket(),
    allSent: () => this.text.allSent(),
    origin: () => `${location.protocol}//${this.state.host || location.host}`,
  })
  readonly lostFile: LostFileActions = {
    text: () => this.text.allDrawn().map((p) => p.characters.map((c) => c.ch).join('')).join('\n'),
    openNew: () => {
      if (this.link.openNewFile()) this.text.dropUnanswered() // typed into the file that is gone, not into this one
    },
  }
  private text: TextView
  private places = new ParagraphPlaces()
  private notices = 0
  private link: DeviceLink
  private people: People
  private features: WindowFeature[]
  private stopLanguage: (() => void) | null = null

  constructor(makeSocket: () => WindowSocket, options: DeviceLinkOptions & { features?: WindowFeature[]; host?: string } = {}) {
    super()
    this.state = composesWindowState(this.device, this.places, options.host ?? '')
    this.account = this.noAccountYet()
    this.people = new People(this.device)
    this.text = new TextView(this.device, { sleep: options.sleep, renames: this.places })
    const steps = new PendingSteps(this.device, { sleep: options.sleep })
    const invitations = new Invitations(this.device, () => this.needOpenSocket())
    this.invitations = invitations
    this.features = [this.people, invitations, new OtherDevices(this.device), this.text, steps, new HistoryLog(this.device), ...(options.features ?? [])]
    this.link = new DeviceLink(this.device, makeSocket, (welcome, socket) => this.welcome(welcome, socket), options)
  }

  /** Connect, or take a socket the device already welcomed; a refused hello is thrown. */
  async open(welcomed?: { socket: WindowSocket; welcome: Welcome }): Promise<void> {
    await this.link.open(welcomed)
    this.stopLanguage ??= onLanguageChange((tag) => void this.tellLanguage(tag))
  }

  close(): void {
    this.stopLanguage?.()
    this.stopLanguage = null
    this.link.close()
  }

  /** Resolves when connecting again, if it was started, is over (for tests). */
  settled(): Promise<void> {
    return this.link.settled()
  }

  /** Tell the others where this window is. */
  show(regions: Region[]): Promise<void> {
    return this.people.show(regions)
  }

  /** The socket the window is open on; a request while it is not open is refused, as the device cannot take it
   *  (skeleton §2.7: the window refuses typing until it is back). */
  needOpenSocket(): WindowSocket {
    const socket = this.link.socket
    if (!socket || this.device.status !== 'open') throw new WindowClosed(null)
    return socket
  }

  // ---------------------------------------------------------------------------- what the window says
  notice(text: string, kind: Notice['kind'] = 'info', actions?: readonly NoticeAction[]): void {
    this.state.notice = { id: ++this.notices, kind, text, ...(actions ? { actions } : {}) }
  }

  notBuilt(): void {
    this.notice(t('This is not in this build yet.'))
  }

  get readOnly(): boolean {
    return this.state.me.role === 'viewer' || this.device.out !== null
  }

  /** Refuses a change to someone who may only look, and tells her so: nothing is drawn or sent. */
  private refused(): boolean {
    if (!this.device.me || !this.readOnly) return false
    this.tellLookOnly()
    return true
  }

  tellLookOnly(): void {
    this.notice(lookOnlyWords(t), 'warning')
  }

  async ping(): Promise<number | null> {
    const from = performance.now()
    try {
      await this.needOpenSocket().request('ping', {})
      return Math.round(performance.now() - from)
    } catch {
      return null
    }
  }

  // ---------------------------------------------------------------------------- the text
  /** Edits go out one at a time: this waits for the last of them, but not for a device that is lost. */
  async flush(): Promise<void> {
    await this.text.allSent()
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

  /** What is built of the people of a document: who they are. */
  private noAccountYet(): AccountActions {
    const no = () => {
      this.notBuilt()
      return Promise.resolve(false as const)
    }
    return { addUser: no, changeRole: no, removePerson: no, roster: () => this.roster(), leave: no, proposeOwner: no, acceptOwner: no, changePassword: () => no().then(() => t('This is not in this build yet.')) }
  }

  /** The users of the document with what each may do; `false`, and the person is told, when the device doesn't answer. */
  private async roster(): Promise<{ user: string; role: Role }[] | false> {
    try {
      return await this.needOpenSocket().request('roster', {})
    } catch (error) {
      this.notice(error instanceof Refused ? error.message : t('The connection to your device was lost.'), 'warning')
      return false
    }
  }

  private welcome(welcome: Welcome, socket: WindowSocket) {
    const s = this.device
    s.doc = welcome.doc
    s.name = welcome.name
    s.me = { id: welcome.id, user: welcome.user, role: welcome.role, color: welcome.color }
    s.branch = welcome.branch
    s.version = welcome.version
    s.created ||= welcome.created // only the first welcome can say so; connecting again makes nothing
    socket.on('command', ({ version }) => {
      s.version = version
    })
    for (const feature of this.features) feature.welcome(welcome, socket)
    if (welcome.locale !== languageNow()) void this.tellLanguage(languageNow(), socket)
  }

  /** The person chose another App Language: the device speaks it to this window from now on (D323). No answer, or a
   *  refusal, changes nothing the person would notice. */
  private async tellLanguage(tag: string, socket = this.link.socket): Promise<void> {
    try {
      await socket?.request('set_locale', { locale: tag })
    } catch {
      // the interface is already in the new language; only the device's own messages stay in the old one
    }
  }
}

/** `text` without U+FFFC, which stands for a reference or an object in the text the window draws, and for nothing when
 *  it is typed or pasted. */
const withoutPlaceholders = (text: string) => text.replaceAll('\uFFFC', '')
