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
  state: 'connecting' | 'waiting' | 'accepted' | 'declined' | 'not_reached' | 'busy' | 'own_device' | 'other_device'
}

/** Another device this one knows. */
export interface Place {
  id: string
  /** As this person calls it, else as it calls itself. */
  name: string
  /** `null` when it can't be reached, and connects by itself. */
  address: string | null
  state: 'online' | 'offline' | 'connecting' | 'not_reached' | 'other_device'
  /** The different device that answers at its address. */
  other: { name: string; address: string } | null
  /** The ids of the documents both had when it last told; some may have gone here since. */
  documents: string[]
}

/** What the person changes of a place: its name on this device, and its address; `null` for what stays. */
export interface PlaceChange {
  name: string | null
  address: string | null
}
/** Why a place's address was not changed: the device's own word for it, or `unreachable`. */
export type PlaceRefusal = 'other_device' | 'own_device' | 'no_address' | 'no_place' | 'unreachable'
const PLACE_REFUSALS: readonly string[] = ['other_device', 'own_device', 'no_address', 'no_place']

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

  async function post(path: string, body?: unknown, signal?: AbortSignal): Promise<Response | null> {
    try {
      const sent = body === undefined ? {} : { headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }
      return await ask(`${origin}/api/device/${path}`, { method: 'POST', ...sent, ...(signal ? { signal } : {}) })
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

  /** Calls this device `name`: whether that was done. */
  async function renameDevice(name: string): Promise<boolean> {
    return !!(await post('name', { name }))?.ok
  }

  /** Changes the place `id`: done, or why its address was not changed, and which other device answered there. The address stays as it
   *  is once `signal` says so before that is known. */
  async function changePlace(id: string, change: PlaceChange, signal?: AbortSignal): Promise<{ done: true } | { refused: PlaceRefusal; device?: string }> {
    const answer = await post(`places/${id}`, change, signal)
    if (answer?.ok) return { done: true }
    const said = (await answer?.json().catch(() => null)) as { error?: string; device?: string } | null | undefined
    const refused = said?.error && PLACE_REFUSALS.includes(said.error) ? (said.error as PlaceRefusal) : 'unreachable'
    return { refused, ...(said?.device ? { device: said.device } : {}) }
  }

  /** Dials the place `id` now: the device tells how that goes. */
  async function connect(id: string): Promise<void> {
    await post(`places/${id}/connect`)
  }

  /** Removes the place `id`: whether it is gone. */
  async function removePlace(id: string): Promise<boolean> {
    const answer = await post(`places/${id}/remove`)
    return !!answer && (answer.ok || answer.status === 404)
  }

  return { told, inDialog, follow, send, act, renameDevice, changePlace, connect, removePlace }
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

/** What is said of a place beside its name. */
export function placeWords(place: Place): string {
  return {
    online: () => t('online'),
    offline: () => t('not online'),
    connecting: () => t('connecting…'),
    not_reached: () => t('not reached'),
    other_device: () => t('a different device answers'),
  }[place.state]()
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
  const ended = ['accepted', 'declined', 'not_reached', 'busy', 'other_device']
  return (told?.sent ?? []).filter((offer) => ended.includes(offer.state) && !inDialog.has(offer.offer))
}
