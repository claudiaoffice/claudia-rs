// Opening a document on the window's `claudia` device (Taiga #1048): the first hello, and the session that keeps the
// window's socket from then on.
import type { Hello } from '../protocol-4.generated'
import { translate as t } from '../i18n'
import { DeviceComposesSession, type WindowFeature } from './device-composes-session'
import type { DeviceLinkOptions } from './device-link'
import { Refused, type SocketLike } from './framing'
import { WindowSocket } from './window-socket'

/** What the person typed to open or create a document. */
export interface DeviceOpening {
  /** The document's id; a hello that creates ignores it, and the welcome's `doc` names the new one. */
  doc: string
  /** What a new document is called (D3097). */
  name?: string
  /** The window socket's address for a document id. */
  url: (doc: string) => string
  user: string
  /** With `code`, the one they choose. */
  password: string
  /** The one-time code of somebody invited, who opens the document for the first time (D3195). */
  code?: string
  create?: boolean
  /** The file a new document is made of, as the device named it when it read it (D3255). */
  import?: string
  locale?: string
  socket?: (url: string) => SocketLike
}

/** The longest name of a document or an author, in characters, as the device takes it (D3097). */
const LONGEST_NAME = 200

/** The waits before the hello is said again to a document whose file is settling, about 15 s in all: a file just put into
 *  the working folder, or changed there, opens a moment later (D3225). */
const SETTLING_WAITS = [250, 500, ...Array<number>(14).fill(1000)]

/** Open the document: the session, welcomed and open. The opening's socket stays the session's, so that the device sees
 *  one window come, not one that comes, goes and comes again. A refused hello, or a socket closed before the welcome,
 *  is thrown. */
export async function openOnDevice(
  opening: DeviceOpening,
  options: DeviceLinkOptions & { features?: WindowFeature[] } = {},
): Promise<DeviceComposesSession> {
  const names = opening.create ? [opening.name ?? '', opening.user] : []
  if (names.some((name) => [...name].length > LONGEST_NAME)) {
    throw new Refused('bad_request', t('A name has at most {n} characters.', { n: LONGEST_NAME }))
  }
  let first
  let welcome
  try {
    ;({ first, welcome } = await firstWelcome(opening, options.sleep))
  } catch (error) {
    // A name the list does not know was sent as an id, which it is not (`documentToOpen`), or names nothing here.
    const unknown = !opening.create && error instanceof Refused && (error.code === 'bad_request' || error.code === 'not_found')
    if (unknown) throw new Refused(error.code, t('There is no document “{name}” here.', { name: opening.doc }))
    throw error
  }
  if (welcome.app !== 'composes') {
    first.close()
    // The window refuses, not the device: it has no view for another app's document yet. Of protocol 4's codes,
    // `not_in_this_build` (D3128) is the nearest: this build of the web does not serve it.
    throw new Refused('not_in_this_build', t('This window shows only texts from a claudia device.'))
  }
  // Connecting again goes to the document the welcome named, which a hello that created made, and makes nothing; and it is
  // with the password, as a code works once.
  const session = new DeviceComposesSession(() => socketOf({ ...opening, code: undefined }, welcome.doc, false), options)
  await session.open({ socket: first, welcome })
  return session
}

/** The first socket the device welcomes. A hello refused as the document is being opened again is said again, but never one
 *  that creates: it may have made its document. */
async function firstWelcome(asked: DeviceOpening, sleep = (ms: number) => new Promise<void>((end) => setTimeout(end, ms))) {
  let opening = asked
  for (let attempt = 0; ; attempt++) {
    const first = socketOf(opening, opening.doc, opening.create === true)
    try {
      return { first, welcome: await first.connect() }
    } catch (error) {
      first.abandon() // a hello refused by an answer leaves the socket open
      // Asked again, a code is used up when the device had taken it before it had to start the document again: then the person
      // is in, and has their password.
      if (attempt > 0 && opening.code !== undefined && error instanceof Refused && error.code === 'code_used') {
        opening = { ...opening, code: undefined }
        continue
      }
      const wait = SETTLING_WAITS[attempt]
      const settles = !opening.create && error instanceof Refused && error.code === 'restarted'
      if (!settles || wait === undefined) throw error
      await sleep(wait)
    }
  }
}

function socketOf(opening: DeviceOpening, doc: string, create: boolean): WindowSocket {
  const hello: Hello = { protocol: 4, user: opening.user, password: opening.password }
  if (create) {
    hello.create = true
    if (opening.name !== undefined) hello.name = opening.name
    if (opening.import !== undefined) hello.import = opening.import
  }
  if (opening.code !== undefined) hello.one_time_code = opening.code
  if (opening.locale !== undefined) hello.locale = opening.locale
  return new WindowSocket({ url: opening.url(doc), hello, socket: opening.socket })
}
