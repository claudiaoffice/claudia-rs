// The claudia device this page is from (E18.14, D3214): its name and address, its places and the offers between them. The
// device sends all of it each time something changed; what the person does goes back over HTTP, and shows once the device
// says so. One for the page, so that the front page and a document's window show the same.
import { reactive, ref } from 'vue'
import { translate as t } from './i18n'
import { currentLocale } from './locale'

/** A document that is offered. */
export interface OfferedFile {
  /** Empty when it has no name. */
  name: string
  /** `null` for an app this version doesn't know. */
  app: 'composes' | 'computes' | 'creates' | null
  /** How many bytes its file has. */
  size: number
}

/** What another person offers this one. */
export interface ReceivedOffer {
  offer: string
  /** What the other device calls itself. */
  from: string
  from_address: string
  from_a_place: boolean
  file: OfferedFile
  state: 'asked' | 'coming' | 'arrived' | 'failed' | 'withdrawn'
  /** The document's id, once it is here. */
  document: string | null
}

/** What this person offers another. */
export interface SentOffer {
  offer: string
  document: string
  /** What the other device calls itself; empty until it was reached. */
  to: string
  to_address: string | null
  file: OfferedFile
  state: 'connecting' | 'waiting' | 'accepted' | 'declined' | 'not_reached' | 'busy' | 'own_device'
}

/** Another device this one knows. */
export interface Place {
  id: string
  name: string
  /** `null` when it can't be reached, and connects by itself. */
  address: string | null
  online: boolean
}

/** All the device tells. */
export interface DeviceTold {
  device: { name: string; address: string | null; reach: 'reachable' | 'no_network' | 'turned_off' }
  places: Place[]
  received: ReceivedOffer[]
  sent: SentOffer[]
}

export type OfferAction = 'accept' | 'decline' | 'take-back' | 'dismiss'
/** Whom a document is sent to: an address as typed, or a place's id. */
export type SendTo = { address: string } | { place: string }
/** Why a document was not offered: the device's own word for it, or `unreachable`. */
export type SendRefusal = 'no_address' | 'no_document' | 'no_place' | 'unreachable'

/** What this needs of the browser, for the tests. */
export interface DeviceDeps {
  WebSocket: new (url: string) => Pick<WebSocket, 'onmessage' | 'onclose' | 'close'>
  fetch: typeof fetch
  setTimeout: (run: () => void, ms: number) => unknown
}

/** How long until the device is asked again, once it is gone, as when claudia was stopped. */
const AGAIN_MS = 2000

/** The device at `origin`. */
export function useDeviceAt(origin: string, deps?: Partial<DeviceDeps>) {
  const Socket = deps?.WebSocket ?? globalThis.WebSocket
  const ask = deps?.fetch ?? ((...asked: Parameters<typeof fetch>) => globalThis.fetch(...asked))
  const later = deps?.setTimeout ?? ((run: () => void, ms: number) => globalThis.setTimeout(run, ms))
  /** What the device told last; `null` until it did, and while it is gone: what it told then may no longer be so. */
  const told = ref<DeviceTold | null>(null)
  /** The offers a dialog of this page shows: no notice says the same beside it. */
  const inDialog = reactive(new Set<string>())

  function follow() {
    const url = new URL('/api/device/events', origin)
    url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
    const socket = new Socket(url.toString())
    socket.onmessage = (event: MessageEvent) => {
      told.value = JSON.parse(String(event.data)) as DeviceTold
    }
    socket.onclose = () => {
      told.value = null
      later(follow, AGAIN_MS)
    }
  }

  async function post(path: string, body?: unknown): Promise<Response | null> {
    try {
      const sent = body === undefined ? {} : { headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }
      return await ask(`${origin}/api/device/${path}`, { method: 'POST', ...sent })
    } catch {
      return null
    }
  }

  /** Offers `document` to `to`: the offer, whose state the device then tells, or why it was not made. */
  async function send(document: string, to: SendTo): Promise<{ offer: string } | { refused: SendRefusal }> {
    const answer = await post('offers', { document, to })
    const said = (await answer?.json().catch(() => null)) as { offer?: string; error?: SendRefusal } | null | undefined
    if (answer?.ok && said?.offer) return { offer: said.offer }
    return { refused: said?.error ?? 'unreachable' }
  }

  /** Does `action` with `offer`. What is no longer possible, as it was answered in another window, needs no word: the device
   *  tells what became of it. */
  async function act(offer: string, action: OfferAction): Promise<void> {
    await post(`offers/${encodeURIComponent(offer)}/${action}`)
  }

  return { told, inDialog, follow, send, act }
}

export type Device = ReturnType<typeof useDeviceAt>

let own: Device | undefined
/** The device this page is from, followed from the first time it is asked for. */
export function useThisDevice(): Device {
  if (!own) {
    own = useDeviceAt(location.origin)
    own.follow()
  }
  return own
}

/** Whether `address`, as typed, is an IPv6 address, or meant as one: no other address has two colons. claudia is reached at IPv4
 *  addresses unless somebody set it otherwise (D3212). */
export const isIpv6 = (address: string): boolean => address.split(':').length > 2

/** What a document is called in a sentence. */
export const nameOf = (file: OfferedFile): string => file.name || t('Untitled')

/** "Text · 240 KB · from 192.168.1.10". */
export function fileWords(offer: ReceivedOffer): string {
  const kinds = { composes: () => t('Text'), computes: () => t('Table'), creates: () => t('Slides') }
  const kind = offer.file.app ? kinds[offer.file.app]() : t('Document')
  return t('{kind} · {size} · from {address}', { kind, size: sizeWords(offer.file.size), address: offer.from_address })
}

/** `bytes` as people say it: at least 1 KB, and MB with one digit after the point. */
export function sizeWords(bytes: number): string {
  if (bytes < 1_000_000) return t('{count} KB', { count: Math.max(1, Math.round(bytes / 1000)) })
  const digits = { minimumFractionDigits: 1, maximumFractionDigits: 1 }
  return t('{count} MB', { count: (bytes / 1_000_000).toLocaleString(currentLocale(), digits) })
}

/** The offers of others a page shows a notice for: what is asked, and what became of it. */
export function receivedToTell(told: DeviceTold | null): ReceivedOffer[] {
  return (told?.received ?? []).filter((offer) => offer.state !== 'coming')
}

/** The offers of this person a page shows a notice for: those that ended, but for the ones a dialog shows. */
export function sentToTell(told: DeviceTold | null, inDialog: ReadonlySet<string>): SentOffer[] {
  const ended = ['accepted', 'declined', 'not_reached', 'busy']
  return (told?.sent ?? []).filter((offer) => ended.includes(offer.state) && !inDialog.has(offer.offer))
}
