// How every test connects two devices (E18.14): as two people do it. One sends the other a document over the device's own
// HTTP routes (D3214), the other accepts, and each device is a place of the other's from then on, also after a restart.
/** What sending needs of a device: a harness device, or a VM's claudia. */
export interface SendingDevice {
  readonly name: string
  /** The address of its page. */
  readonly url: string
}

/** How long the other device may take to be asked, and to have the document. */
const WITHIN_MS = 30_000

async function post(device: SendingDevice, path: string, body?: unknown): Promise<Response> {
  return fetch(`${device.url}/api/device/${path}`, { method: 'POST', ...(body === undefined ? {} : { body: JSON.stringify(body) }) })
}

/** Does `action` with `offer` on `device`, as soon as that is possible. */
export async function acts(device: SendingDevice, offer: string, action: 'accept' | 'dismiss'): Promise<void> {
  const until = Date.now() + WITHIN_MS
  for (;;) {
    const answer = await post(device, `offers/${offer}/${action}`)
    if (answer.status === 204) return
    if (answer.status !== 409 || Date.now() > until) throw new Error(`${device.name} could not ${action} the offer: ${String(answer.status)} ${await answer.text()}`)
    await new Promise((later) => setTimeout(later, 25))
  }
}

/** `from` sends `document` to the device reached at `address`, which is `to`, whose person accepts. Both have the document
 *  then, and no notice of it stays in their windows. */
export async function sendAndAccept(from: SendingDevice, to: SendingDevice, address: string, document: string): Promise<void> {
  const answer = await post(from, 'offers', { document, to: { address } })
  if (!answer.ok) throw new Error(`${from.name} could not send ${document}: ${String(answer.status)} ${await answer.text()}`)
  const { offer } = (await answer.json()) as { offer: string }
  await acts(to, offer, 'accept')
  await Promise.all([acts(to, offer, 'dismiss'), acts(from, offer, 'dismiss')])
}

/** The person of `device` removes every place of it. */
export async function removePlaces(device: SendingDevice): Promise<void> {
  const events = new WebSocket(`${device.url.replace(/^http/, 'ws')}/api/device/events`)
  const first = new Promise<string>((resolve, reject) => {
    events.addEventListener('message', (event) => { resolve(String(event.data)); }, { once: true })
    events.addEventListener('error', () => { reject(new Error(`${device.name} does not say what its places are`)); }, { once: true })
  })
  const { places } = JSON.parse(await first) as { places: { id: string }[] }
  events.close()
  for (const { id } of places) {
    const answer = await post(device, `places/${id}/remove`)
    if (!answer.ok) throw new Error(`${device.name} could not remove a place: ${String(answer.status)}`)
  }
}
