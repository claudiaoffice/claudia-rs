// The session of a document window on a `claudia` device, whatever the app, on protocol 4 (D3305): the feature modules that
// every window has, over one reactive state (D3117). The window of an app puts a thin session on it, with the modules it needs
// besides (`device-composes-session.ts`).
import type { Region, Role, Welcome } from '../protocol-4.generated'
import { languageNow, onLanguageChange, translate as t } from '../i18n'
import { lookOnlyWords } from '../fits/conditions'
import type { AccountActions, DocumentWindowSession, LostFileActions } from '../window-session'
import type { BaseState, Notice, NoticeAction } from '../window-state'
import { NotBuiltSession } from './not-built'
import { emptyOtherDevices, OtherDevices, type OtherDevicesState } from './other-devices'
import { emptyPeople, People, type PeopleState } from './people'
import { DeviceLink, type DeviceLinkOptions, type DeviceLinkState } from './device-link'
import { DeviceOfficeFiles } from './office-files'
import { emptyHistoryLog, HistoryLog, type HistoryLogState } from './history-log'
import { Invitations, noInvitations, type DevicePeople, type InvitationsState } from './invitations'
import { emptyPendingSteps, PendingSteps, type PendingStepsState } from './pending-steps'
import { Refused } from './framing'
import { WindowClosed, type WindowSocket } from './window-socket'

/** A part of the window that keeps what it needs from each welcome and listens on each new socket: people, other
 *  devices, the text view and the history are, and the session may be given more. */
export interface WindowFeature {
  /** The menu actions it does (`menus.generated.ts`): the others say that they are not in this build yet (D3108). */
  readonly actions?: readonly string[]
  welcome(welcome: Welcome, socket: WindowSocket): void
}

/** Who this window is, as the welcome says. */
export interface Me {
  id: number
  user: string
  role: Role
  color: string
}

/** What the session of every document window keeps: the parts of its modules, and who it is. The window draws from the state
 *  worked out of it (`document-window-state.ts`). */
export interface DocumentWindowState extends DeviceLinkState, PeopleState, OtherDevicesState, PendingStepsState, HistoryLogState, InvitationsState {
  /** The app whose window this is. */
  app: string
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

/** What a window of `app` keeps before its first welcome. */
export function emptyDocumentWindow<App extends string>(app: App): DocumentWindowState & { app: App } {
  return {
    app,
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
    ...emptyPendingSteps(),
    ...emptyHistoryLog(),
    ...noInvitations(),
  }
}

/** The menu actions of the window itself, which need no module: those of its frame. */
const FRAME_ACTIONS = [
  'file.new',
  'file.open',
  'file.open-file',
  'file.close',
  'file.manage.send',
  'view.panel',
  'view.dark',
  'config.language.en',
  'config.language.de',
  'config.shortcuts',
  'help.about',
] as const

export interface DeviceSessionOptions extends DeviceLinkOptions {
  features?: WindowFeature[]
  host?: string
}

/** What the window of an app brings to its session. */
export interface WindowParts<Kept extends DocumentWindowState, Drawn extends BaseState> {
  /** What the modules keep, as protocol 4 says it: reactive. */
  device: Kept
  /** What the window's components draw, worked out of `device`. */
  state: Drawn
  /** The modules the app has besides those of every window. */
  features: WindowFeature[]
  /** The menu actions the app's window does by itself, without a module. */
  actions: readonly string[]
}

/** The session of a document window on its device: it puts the device link, people, other devices, the history and the modules
 *  of its app together over one reactive state, and gives the window's components what they ask for. */
export abstract class DeviceDocumentSession<Kept extends DocumentWindowState = DocumentWindowState, Drawn extends BaseState = BaseState>
  extends NotBuiltSession
  implements DocumentWindowSession
{
  readonly device: Kept
  readonly state: Drawn
  readonly builtActions: ReadonlySet<string>
  readonly fonts = null // the page's own fonts are drawn with
  readonly account: AccountActions
  readonly invitations: DevicePeople
  readonly officeFiles = new DeviceOfficeFiles({
    socket: () => this.needOpenSocket(),
    allSent: () => this.allSent(),
    origin: () => `${location.protocol}//${this.state.host || location.host}`,
  })
  readonly lostFile: LostFileActions = {
    text: () => this.shownText(),
    openNew: () => {
      if (this.link.openNewFile()) this.dropUnsent() // meant for the file that is gone, not for this one
    },
  }
  private notices = 0
  private link: DeviceLink
  private people: People
  private features: WindowFeature[]
  private stopLanguage: (() => void) | null = null

  constructor(parts: WindowParts<Kept, Drawn>, makeSocket: () => WindowSocket, options: DeviceSessionOptions = {}) {
    super()
    this.device = parts.device
    this.state = parts.state
    this.account = this.noAccountYet()
    this.people = new People(this.device)
    const steps = new PendingSteps(this.device, { sleep: options.sleep })
    const invitations = new Invitations(this.device, () => this.needOpenSocket())
    this.invitations = invitations
    this.features = [this.people, invitations, new OtherDevices(this.device), ...parts.features, steps, new HistoryLog(this.device), ...(options.features ?? [])]
    this.builtActions = new Set<string>([...FRAME_ACTIONS, ...parts.actions, ...this.features.flatMap((feature) => feature.actions ?? [])])
    this.link = new DeviceLink(this.device, makeSocket, (welcome, socket) => this.welcome(welcome, socket), options)
  }

  // ---------------------------------------------------------------------------- what only the window of an app knows
  // Abstract on purpose: an app that forgot one would lose words, of a file or of the last copy there is.
  /** Resolves once everything done in this window is sent: whether the device has it. */
  protected abstract allSent(): Promise<boolean>

  /** All of the text the window shows, a line for each paragraph. */
  protected abstract shownText(): string

  /** Lets go of what is not sent yet. */
  protected abstract dropUnsent(): void

  // ---------------------------------------------------------------------------- the connection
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
  protected refused(): boolean {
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

  /** Changes go out one at a time: this waits for the last of them, but not for a device that is lost. */
  async flush(): Promise<void> {
    await this.allSent()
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
