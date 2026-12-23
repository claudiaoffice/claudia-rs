// The session of a composes window on a `claudia` device, on protocol 4 (Taiga #1048): the feature modules over one
// reactive state. The protocol 3 sessions (`base-session.ts` and the apps') are not this; they stay as they are until
// their parts move.
import { reactive } from 'vue'
import type { Region, Role, Welcome } from '../protocol-4.generated'
import { languageNow, onLanguageChange } from '../i18n'
import { emptyOtherDevices, OtherDevices, type OtherDevicesState } from './other-devices'
import { emptyPeople, People, type PeopleState } from './people'
import { DeviceLink, type DeviceLinkOptions, type DeviceLinkState } from './device-link'
import { emptyTextView, TextView, type TextViewState } from './text-view'
import { emptyPendingSteps, PendingSteps, type PendingStepsState } from './pending-steps'
import { WindowClosed, type WindowSocket } from './window-socket'

/** A part of the window that keeps what it needs from each welcome and listens on each new socket: people, other
 *  devices and the text view are, and the session may be given more. */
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

/** Everything a composes window on a device shows of its session: the parts of each module, and who it is. */
export interface ComposesWindowState extends DeviceLinkState, PeopleState, OtherDevicesState, TextViewState, PendingStepsState {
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
  }
}

/** The session of a composes window on its device: it composes the device link, people and other devices (and the
 *  features it is given) over one reactive state, which the window draws from (D3117). */
export class DeviceComposesSession {
  readonly state: ComposesWindowState = reactive(initialState())
  /** The text the window shows and types in (Taiga #1055). */
  readonly text: TextView
  private link: DeviceLink
  private people: People
  private features: WindowFeature[]
  private stopLanguage: (() => void) | null = null

  constructor(makeSocket: () => WindowSocket, options: DeviceLinkOptions & { features?: WindowFeature[] } = {}) {
    this.people = new People(this.state)
    this.text = new TextView(this.state, { sleep: options.sleep })
    const steps = new PendingSteps(this.state, { sleep: options.sleep })
    this.features = [this.people, new OtherDevices(this.state), this.text, steps, ...(options.features ?? [])]
    this.link = new DeviceLink(this.state, makeSocket, (welcome, socket) => this.welcome(welcome, socket), options)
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
    if (!socket || this.state.status !== 'open') throw new WindowClosed(null)
    return socket
  }

  private welcome(welcome: Welcome, socket: WindowSocket) {
    const s = this.state
    s.doc = welcome.doc
    s.name = welcome.name
    s.me = { id: welcome.id, user: welcome.user, role: welcome.role, color: welcome.color }
    s.branch = welcome.branch
    s.version = welcome.version
    s.created ||= welcome.created // only the first welcome can say so; connecting again makes nothing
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
