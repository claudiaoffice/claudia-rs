// The device a page is from (E18.14, D3214): following what it tells, sending a document, and the words of the notices and
// of the Send Document window.
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp, ref } from 'vue'
import { renderToString } from 'vue/server-renderer'
import SendDocumentDialog from '~/components/dialogs/SendDocumentDialog.vue'
import DeviceNameDialog from '~/components/start/DeviceNameDialog.vue'
import OtherPlaces from '~/components/start/OtherPlaces.vue'
import PlaceDialog from '~/components/start/PlaceDialog.vue'
import ThisPlace from '~/components/start/ThisPlace.vue'
import OfferNotices from '~/components/ui/OfferNotices.vue'
import TransText from '~/components/ui/TransText.vue'
import { fileWords, isIpv6, placeWords, receivedToTell, sentToTell, sizeWords, useDeviceAt, type DeviceTold, type Place, type ReceivedOffer, type SentOffer } from '~/lib/this-device'

const thesis = { name: 'Thesis', app: 'composes', size: 240_000 } as const
const asked: ReceivedOffer = { offer: '7f3a', from: 'Ana’s laptop', from_address: '192.168.1.10', from_a_place: false, file: thesis, state: 'asked', document: null }
const sent: SentOffer = { offer: '9b1c', document: 'd-1', to: 'Ben’s laptop', to_address: '192.168.1.23', file: thesis, state: 'waiting' }
const bens: Place = { id: 'b-1', name: 'Ben’s laptop', address: '192.168.1.23', state: 'online', other: null, documents: ['d-1'] }
const told = (more: Partial<DeviceTold> = {}): DeviceTold => ({
  device: { name: 'Ben’s laptop', address: '192.168.1.23', reach: 'reachable' },
  places: [],
  received: [],
  sent: [],
  ...more,
})

const now = ref<DeviceTold | null>(null)
vi.mock('~/lib/this-device', async (original) => ({
  ...(await original<typeof import('~/lib/this-device')>()),
  useThisDevice: () => ({ told: now, inDialog: new Set<string>(), act: vi.fn(), send: vi.fn(), renameDevice: vi.fn(), changePlace: vi.fn(), connect: vi.fn(), removePlace: vi.fn() }),
}))

/** What a component shows while the device tells `says`, without its markup. */
async function drawn(component: Parameters<typeof createSSRApp>[0], says: DeviceTold | null, props = {}): Promise<string> {
  now.value = says
  const app = createSSRApp(component, props)
  app.component('TransText', TransText)
  app.component('AppIcon', { template: '<i />' })
  app.component('PencilIcon', { template: '<i />' })
  app.component('PlaceDialog', PlaceDialog)
  app.component('DeviceNameDialog', DeviceNameDialog)
  const html = await renderToString(app)
  return html.replace(/<!--.*?-->/gs, '').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim()
}

/** A device whose sockets and answers the test gives. */
function scripted(answer: () => Promise<Response> = () => Promise.resolve(new Response(null, { status: 204 }))) {
  const sockets: { url: string; onmessage: ((event: MessageEvent) => void) | null; onclose: (() => void) | null; close: () => void }[] = []
  const waits: (() => void)[] = []
  const fetch = vi.fn((..._asked: Parameters<typeof globalThis.fetch>) => answer())
  class Socket {
    onmessage = null
    onclose = null
    close = () => {}
    constructor(readonly url: string) {
      sockets.push(this)
    }
  }
  const device = useDeviceAt('http://127.0.0.1:8765', { WebSocket: Socket as never, fetch, setTimeout: (run) => waits.push(run) })
  return { device, sockets, waits, fetch }
}

describe('following the device', () => {
  it('keeps what it told last, and nothing once it is gone, until it is back', () => {
    const { device, sockets, waits } = scripted()
    device.follow()
    expect(sockets[0]!.url).toBe('ws://127.0.0.1:8765/api/device/events')
    expect(device.told.value).toBeNull()
    sockets[0]!.onmessage!({ data: JSON.stringify(told({ received: [asked] })) } as MessageEvent)
    expect(device.told.value?.received).toEqual([asked])
    sockets[0]!.onclose!()
    expect(device.told.value).toBeNull()
    waits[0]!()
    expect(sockets).toHaveLength(2)
    // All of it anew: what was asked before is over.
    sockets[1]!.onmessage!({ data: JSON.stringify(told({ received: [] })) } as MessageEvent)
    expect(device.told.value?.received).toEqual([])
  })

  it('sends a document, and says why it was not', async () => {
    const made = scripted(() => Promise.resolve(Response.json({ offer: '7f3a' })))
    expect(await made.device.send('d-1', { address: '192.168.1.23' })).toEqual({ offer: '7f3a' })
    const [url, request] = made.fetch.mock.calls[0]!
    expect(url).toBe('http://127.0.0.1:8765/api/device/offers')
    expect(JSON.parse(String(request?.body))).toEqual({ document: 'd-1', to: { address: '192.168.1.23' } })
    const refused = scripted(() => Promise.resolve(Response.json({ error: 'no_address' }, { status: 422 })))
    expect(await refused.device.send('d-1', { address: 'a b' })).toEqual({ refused: 'no_address' })
    const odd = scripted(() => Promise.resolve(new Response('', { status: 500 })))
    expect(await odd.device.send('d-1', { place: '05' })).toEqual({ refused: 'unreachable' })
    const gone = scripted(() => Promise.reject(new TypeError('gone')))
    expect(await gone.device.send('d-1', { place: '05' })).toEqual({ refused: 'unreachable' })
    await gone.device.act('7f3a', 'accept')
    expect(gone.fetch.mock.calls[1]![0]).toBe('http://127.0.0.1:8765/api/device/offers/7f3a/accept')
  })
})

describe('what the person does with places', () => {
  const answers = (body: unknown, status: number) => scripted(() => Promise.resolve(Response.json(body, { status })))

  it('changes a place, and says why its address was not changed', async () => {
    const done = scripted()
    expect(await done.device.changePlace('b-1', { name: 'Ben at home', address: null })).toEqual({ done: true })
    const [url, request] = done.fetch.mock.calls[0]!
    expect(url).toBe('http://127.0.0.1:8765/api/device/places/b-1')
    expect(request!.body).toBe('{"name":"Ben at home","address":null}')
    const other = answers({ error: 'other_device', device: 'Office PC' }, 409)
    expect(await other.device.changePlace('b-1', { name: '', address: '192.168.1.75' })).toEqual({ refused: 'other_device', device: 'Office PC' })
    expect(await answers({ error: 'overtaken' }, 409).device.changePlace('b-1', { name: '', address: null })).toEqual({ refused: 'unreachable' })
    const gone = scripted(() => Promise.reject(new TypeError('gone')))
    expect(await gone.device.changePlace('b-1', { name: '', address: null })).toEqual({ refused: 'unreachable' })
  })

  it('connects and removes a place, and renames this device', async () => {
    const done = scripted()
    await done.device.connect('b-1')
    expect(await done.device.removePlace('b-1')).toBe(true)
    expect(await done.device.renameDevice('Ana’s desktop')).toBe(true)
    expect(done.fetch.mock.calls.map(([url]) => url)).toEqual(['places/b-1/connect', 'places/b-1/remove', 'name'].map((path) => `http://127.0.0.1:8765/api/device/${path}`))
    expect(await answers({ error: 'no_place' }, 404).device.removePlace('b-1')).toBe(true) // gone in another window
    const gone = scripted(() => Promise.reject(new TypeError('gone')))
    expect([await gone.device.removePlace('b-1'), await gone.device.renameDevice('x')]).toEqual([false, false])
  })
})

describe('the other places', () => {
  const shows = (more: Partial<Place>) => drawn(OtherPlaces, told({ places: [{ ...bens, ...more }] }), { shown: null })

  it('says in words how each is, and offers Connect while it can be dialled', async () => {
    expect(await drawn(OtherPlaces, told(), { shown: null })).toBe('')
    expect(await shows({})).toBe('Other places Ben’s laptop online')
    expect(await shows({ state: 'offline' })).toBe('Other places Ben’s laptop not online Connect')
    expect(await shows({ state: 'offline', address: null })).toBe('Other places Ben’s laptop not online')
    expect(await shows({ state: 'connecting' })).toBe('Other places Ben’s laptop connecting…')
    expect(await shows({ state: 'not_reached' })).toBe('Other places Ben’s laptop not reached Connect')
  })

  it('[must not break: E18.14] says that a different device answers, and claims no more than that no document goes there', async () => {
    const other = { name: 'Office PC', address: '192.168.1.23' }
    expect(await shows({ state: 'other_device', other })).toBe('Other places Ben’s laptop a different device answers Connect “Office PC” answers at 192.168.1.23. No document is sent to it. Change the address…')
    expect(placeWords({ ...bens, state: 'other_device', other })).toBe('a different device answers')
  })
})

describe('what is told', () => {
  it('says a size as people do', () => {
    expect([3, 240_000, 1_250_000].map(sizeWords)).toEqual(['1 KB', '240 KB', '1.3 MB'])
    const kinds = (['composes', 'computes', 'creates', null] as const).map((app) => fileWords({ ...asked, file: { ...thesis, app } }))
    expect(kinds.map((words) => words.split(' · ')[0])).toEqual(['Text', 'Table', 'Slides', 'Document'])
    expect(kinds[0]).toBe('Text · 240 KB · from 192.168.1.10')
  })

  it('tells an IPv6 address from the others', () => {
    for (const address of ['fe80::1', '::1', '[2001:db8::1]:9000', 'fe80::1%eth0']) expect(isIpv6(address), address).toBe(true)
    for (const address of ['192.168.1.23', '192.168.1.23:9000', 'bens-laptop', '']) expect(isIpv6(address), address).toBe(false)
  })

  it('leaves out what is on its way, and what a dialog shows', () => {
    expect(receivedToTell(told({ received: [asked, { ...asked, state: 'coming' }] }))).toEqual([asked])
    const accepted: SentOffer = { ...sent, state: 'accepted' }
    const all = told({ sent: [sent, accepted, { ...sent, offer: '00', state: 'declined' }] })
    expect(sentToTell(all, new Set()).map((offer) => offer.state)).toEqual(['accepted', 'declined'])
    expect(sentToTell(all, new Set([accepted.offer])).map((offer) => offer.state)).toEqual(['declined'])
    expect([receivedToTell(null), sentToTell(null, new Set())]).toEqual([[], []])
  })
})

describe('the notices', () => {
  it('[must not break: E18.14] ask who does not know the device yet, and say what accepting makes of it', async () => {
    const words = await drawn(OfferNotices, told({ received: [asked] }))
    expect(words).toContain('Ana’s laptop wants to send you Thesis')
    expect(words).toContain('Text · 240 KB · from 192.168.1.10')
    expect(words).toContain('You don’t know this device yet. If you accept, it becomes one of your places, and Ben’s laptop one of its places.')
    expect(words).toContain('Accept Decline')
    const known = await drawn(OfferNotices, told({ received: [{ ...asked, from_a_place: true }] }))
    expect(known).not.toContain('You don’t know')
  })

  it('say what became of an offer', async () => {
    const after = (more: Partial<ReceivedOffer>) => drawn(OfferNotices, told({ received: [{ ...asked, ...more }] }))
    expect(await after({ state: 'arrived', document: 'd-1' })).toMatch(/Thesis is on Ben’s laptop now\. .*Open… Later/)
    expect(await after({ state: 'withdrawn' })).toMatch(/Ana’s laptop is no longer sending Thesis ?\. Close/)
    expect(await after({ state: 'failed', file: { ...thesis, name: '' } })).toContain('Untitled could not be kept on Ben’s laptop')
    const answers = (['accepted', 'declined', 'not_reached', 'busy'] as const).map((state) => drawn(OfferNotices, told({ sent: [{ ...sent, state }] })))
    expect(await Promise.all(answers)).toEqual([
      'Ben’s laptop has accepted “Thesis”. Close',
      'Ben’s laptop has declined “Thesis”. Close',
      'No claudia can be reached at 192.168.1.23. “Thesis” was not sent. Close',
      'Ben’s laptop can’t be asked right now. “Thesis” was not sent. Close',
    ])
    expect(await drawn(OfferNotices, told())).toBe('')
  })
})

describe('this place', () => {
  it('shows the address to tell somebody, or why there is none', async () => {
    expect(await drawn(ThisPlace, told(), { shown: true })).toBe('This place Ben’s laptop 192.168.1.23 Copy Tell this address to someone who wants to send you a document.')
    const without = (reach: DeviceTold['device']['reach']) => drawn(ThisPlace, told({ device: { name: 'Ben’s laptop', address: null, reach } }))
    expect(await without('no_network')).toContain('no network Other devices can’t reach this one right now.')
    expect(await without('turned_off')).toContain('not reachable Other devices can’t reach this one: the settings file')
    expect(await drawn(ThisPlace, null)).toBe('This place')
  })
})

describe('Send Document…', () => {
  const props = { document: 'd-1', name: 'Thesis', app: 'composes', onlyUser: false }

  it('asks only for an address while no place is known', async () => {
    const words = await drawn(SendDocumentDialog, told(), props)
    expect(words).toContain('Thesis Text, with its whole history and chat')
    expect(words).toContain('Address')
    expect(words).not.toContain('Another device')
    expect(words).not.toContain('Only you')
    expect(await drawn(SendDocumentDialog, told(), { ...props, onlyUser: true })).toContain('Only you can open “Thesis” so far.')
  })

  it('[must not break: E18.14] keeps the code of who was just invited in sight, and begins with whom to send to', async () => {
    const invited = { user: 'Ben', code: 'K7QM-4PXR' }
    const words = await drawn(SendDocumentDialog, told({ places: [bens], sent: [sent] }), { ...props, invited })
    expect(words).toContain('Ben’s code: K7QM-4PXR Tell Ben yourself; it isn’t sent along. Copy')
    expect(words, 'an older offer is for somebody else').not.toContain('Waiting for')
    expect(words).toMatch(/To Ben’s laptop .*Send Not now$/)
    expect(await drawn(SendDocumentDialog, told({ places: [bens], sent: [sent] }), props)).toContain('Waiting for')
  })

  it('has a place chosen that is online, and for who was just invited one without the document', async () => {
    const studio = { ...bens, id: 'b-2', name: 'Studio PC', documents: [] }
    const away = { ...studio, id: 'b-3', name: 'Attic PC', state: 'offline' as const }
    const chosen = async (places: Place[], more = {}) => {
      now.value = told({ places })
      const app = createSSRApp(SendDocumentDialog, { ...props, ...more })
      app.component('TransText', TransText)
      app.component('AppIcon', { template: '<i />' })
      return /class="on place".*?class="name"[^>]*>([^<]*)</s.exec(await renderToString(app))?.[1]
    }
    const invited = { user: 'Ben', code: 'K7QM-4PXR' }
    expect(await chosen([away, bens, studio])).toBe('Ben’s laptop')
    expect(await chosen([away, bens, studio], { invited })).toBe('Studio PC')
    expect(await chosen([away, bens], { invited })).toBe('Ben’s laptop')
    expect(await chosen([away], { invited })).toBe('Attic PC')
  })

  it('offers the places known first', async () => {
    const places = [
      bens,
      { ...bens, id: 'b-2', name: 'Studio PC', address: null, state: 'offline' as const },
    ]
    expect(await drawn(SendDocumentDialog, told({ places }), props)).toMatch(/Ben’s laptop 192\.168\.1\.23 online Studio PC not online Another device by its address/)
  })
})
