// Opening a document on a `claudia` device (Taiga #1048). The device and the Python server answer at the same address
// (`/api/docs/{id}/ws`), so the window tells them apart by the hello: it says protocol 4 first, and a server that speaks
// protocol 3 refuses that version before anything else (close 4426, D2162), when the window opens it on protocol 3.
import type { SocketLike } from '../protocol'
import { ProtocolError } from '../protocol'
import type { Hello } from '../protocol-4.generated'
import { translate as t } from '../i18n'
import { ComposesSession4, type WindowFeature } from './composes-session'
import type { ReconnectingOptions } from './reconnecting'
import { WindowClosed, WindowSocket } from './window-socket'

/** What the person typed to open or create a document. */
export interface DeviceOpening {
  /** The document's id as typed; a hello that creates ignores it, and the welcome's `doc` names the new one. */
  doc: string
  /** The window socket's address for a document id. */
  url: (doc: string) => string
  user: string
  password: string
  create?: boolean
  locale?: string
  socket?: (url: string) => SocketLike
}

/** The answer of a server that speaks protocol 3 to a hello of protocol 4. */
const OTHER_VERSION_CLOSE = 4426

/** Open the document on protocol 4: the session, welcomed and open; `null` when the server speaks protocol 3. The
 *  opening's socket stays the session's, so that the device sees one window come, not one that comes, goes and comes
 *  again. A refused hello is thrown. */
export async function openOnDevice(
  opening: DeviceOpening,
  options: ReconnectingOptions & { features?: WindowFeature[] } = {},
): Promise<ComposesSession4 | null> {
  const first = socketOf(opening, opening.doc, opening.create === true)
  let welcome
  try {
    welcome = await first.connect()
  } catch (error) {
    first.close() // a hello refused by an answer leaves the socket open
    if (speaksProtocol3(error)) return null
    throw error
  }
  if (welcome.app !== 'composes') {
    first.close()
    throw new ProtocolError('unsupported_app', t('This window shows only texts from a claudia device.'))
  }
  // Connecting again goes to the document the welcome named, which a hello that created made, and makes nothing.
  const session = new ComposesSession4(() => socketOf(opening, welcome.doc, false), options)
  await session.open({ socket: first, welcome })
  return session
}

function socketOf(opening: DeviceOpening, doc: string, create: boolean): WindowSocket {
  const hello: Hello = { protocol: 4, user: opening.user, password: opening.password }
  if (create) hello.create = true
  if (opening.locale !== undefined) hello.locale = opening.locale
  return new WindowSocket({ url: opening.url(doc), hello, socket: opening.socket })
}

function speaksProtocol3(error: unknown): boolean {
  if (error instanceof WindowClosed) return error.closeCode === OTHER_VERSION_CLOSE
  return error instanceof ProtocolError && error.code === 'unsupported_protocol'
}
