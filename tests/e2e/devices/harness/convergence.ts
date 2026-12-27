// Devices that converge (Taiga #1064): two or three real `claudia` programs that share one document, each pair of
// them dialling through a link of its own that a test can make faulty (`faulty-link.ts`), and windows on them scripted
// over protocol 4 (`scripted-window.ts`), so that what the devices do to each other is all a test watches. They
// converge when every device shows the same main for the document, with no step pending: equal fingerprints (D3100).
import { isDeepStrictEqual } from 'node:util'
import { expect } from '@playwright/test'
import type { Fingerprint, HarnessDevice, HarnessDevices } from './devices.js'
import { FaultyLink } from './faulty-link.js'
import { ScriptedWindow } from './scripted-window.js'
import { keptParagraphs } from './composes-window.js'
import { allAreUsers, comeIn, inviteTo } from './inviting.js'

/** The lock settings of the scenarios (one-device.feature's background): 3 words on each side of the caret, a session
 *  ends after 2 seconds without typing, and a claim lasts 10 seconds at most. */
export const IDLE_SECONDS = 2
export const LONGEST_SECONDS = 10
const SETTINGS = `format = 1\n[locks]\nidle = ${String(IDLE_SECONDS)}\nlongest = ${String(LONGEST_SECONDS)}\nradius = 3\n`
/** How long devices may take to converge once nothing is in the way: a step travels at once, but a session's step is
 *  made only once it has been idle, and a connection cut by a fault is noticed after its quiet time and dialled again. */
export const CONVERGE_MS = 30_000
/** The paragraphs the document holds before a test starts, each one a place of its own to type at. */
export const START = ['Ana writes here', 'Ben writes here', 'Cleo writes here']

/** Who dials whom: each entry a dialling device's index and the index of the device it dials, which starts first. */
export type Dials = [dialling: number, dialled: number][]
/** Every pair dials once, the later device the earlier one. */
export const TRIANGLE: Dials = [
  [1, 0],
  [2, 0],
  [2, 1],
]
/** A chain: Ben dials Ana, Cleo dials Ben, and Ana and Cleo have no connection, so Ben passes on what each writes. */
export const CHAIN: Dials = [
  [1, 0],
  [2, 1],
]

/** Devices that share the document `doc`, and the links between them. */
export class Mesh {
  constructor(
    readonly devices: HarnessDevice[],
    readonly doc: string,
    private readonly links: Map<string, FaultyLink>,
  ) {}

  /** The link through which device `dialling` dials device `dialled`. */
  link(dialling: HarnessDevice, dialled: HarnessDevice): FaultyLink {
    const link = this.links.get(linkKey(dialling, dialled))
    if (!link) throw new Error(`${dialling.name} does not dial ${dialled.name}`)
    return link
  }

  /** Opens a window on `device` for the document. */
  async open(device: HarnessDevice): Promise<ScriptedWindow> {
    return ScriptedWindow.open(device, this.doc, `${device.author}'s window`)
  }

  /** Waits until a connection of the document on `device` has caught up (D3164): the device has then met another
   *  for it (D3181), so that it counts itself apart once its connections are gone. Its log's "connected to another
   *  device" comes after the hellos, before the catch-up. */
  async connected(device: HarnessDevice): Promise<void> {
    const window = await this.open(device)
    try {
      await expect.poll(() => window.isConnected, { message: `${device.name} caught up with another device`, timeout: CONVERGE_MS }).toBe(true)
    } finally {
      window.close()
    }
  }

  /** Stops every link. */
  async down(): Promise<void> {
    for (const link of this.links.values()) await link.down()
  }
}

/** `count` devices that share a new document holding `START`, dialling each other as `dials` says, all started and
 *  every link caught up both ways; `prepare` is told of each device before its first start. Ana creates the document and
 *  writes it, invites the others, then stops; they get its file, as a person copies a claudia file, send it to those they dial,
 *  so that they are places of each other, and come in with their codes. */
export async function startMesh(devices: HarnessDevices, count: number, dials: Dials, prepare: (device: HarnessDevice) => void = () => undefined): Promise<Mesh> {
  const all = Array.from({ length: count }, () => {
    const device = devices.make()
    device.writeSettings(SETTINGS)
    prepare(device)
    return device
  })
  const [ana] = all
  if (!ana) throw new Error('a mesh has one device at least')
  const doc = await createDocument(ana)
  const codes = new Map<HarnessDevice, string>()
  for (const device of all) if (device !== ana) codes.set(device, await inviteTo(ana, doc, device.author))
  expect(await ana.stop()).toBe(0)
  const links = new Map<string, FaultyLink>()
  const mesh = new Mesh(all, doc, links)
  for (const [index, device] of all.entries()) {
    if (device !== ana) device.copyDocumentFrom(ana, doc)
    const dialled: [HarnessDevice, FaultyLink][] = []
    for (const [, before] of dials.filter(([dialling]) => dialling === index)) {
      const target = all[before]
      if (!target?.peerAddress || before >= index) throw new Error(`device ${String(index)} dials one not started before it`)
      const link = new FaultyLink(target.peerAddress)
      await link.up()
      links.set(linkKey(device, target), link)
      dialled.push([target, link])
    }
    await device.start()
    for (const [target, link] of dialled) await device.connectTo(target, doc, link.address)
    const code = codes.get(device)
    if (code !== undefined) await comeIn(device, doc, code)
  }
  await Promise.all(all.map((device) => mesh.connected(device)))
  await allAreUsers(all, doc)
  // Each link, not one of each device's: what is typed before a link is up reaches its end another way, and never takes it.
  for (const [name, link] of links) {
    await expect
      .poll(() => link.toDialled.sentCaughtUp && link.toDialling.sentCaughtUp, { message: `the link ${name} caught up`, timeout: CONVERGE_MS })
      .toBe(true)
  }
  return mesh
}

/** Ana creates the document on her device and writes `START`; her device keeps it. Its id. */
async function createDocument(ana: HarnessDevice): Promise<string> {
  await ana.start()
  const window = await ScriptedWindow.open(ana, 'new', "Ana's window")
  await window.caretAtEndOf(0)
  expect((await window.type(START.join('\n'))).refused).toBeNull()
  expect(await window.texts()).toEqual(START)
  window.close()
  await expect.poll(async () => (await keptParagraphs(ana, window.doc)).join('\n'), { timeout: CONVERGE_MS }).toBe(START.join('\n'))
  return window.doc
}

/** Waits until every device of `mesh` shows the same main for its document, with paragraphs that `expected` takes,
 *  within `ms`; then resolves with those paragraphs. A step made after a claim's release stays listed as pending for
 *  good (P2P design, decision 25), so the devices may agree with steps pending; one still hidden is in no text, which
 *  `expected` sees. Fails with what each device shows when they do not converge. */
export async function converge(mesh: Pick<Mesh, 'devices' | 'doc'>, expected: (paragraphs: string[]) => boolean, ms = CONVERGE_MS): Promise<string[]> {
  const until = Date.now() + ms
  let shown: Fingerprint[] = []
  while (Date.now() < until) {
    // Read before the devices are compared: what is made between the two would else be taken for something all of them have.
    const paragraphs = await keptParagraphs(mesh.devices[0] as HarnessDevice, mesh.doc)
    shown = await Promise.all(mesh.devices.map((device) => device.fingerprint(mesh.doc)))
    const [first, ...others] = shown
    if (first && others.every((each) => isDeepStrictEqual(each.main, first.main)) && expected(paragraphs)) return paragraphs
    await new Promise((later) => setTimeout(later, 100))
  }
  const each = mesh.devices.map((device, index) => `${device.name}: ${JSON.stringify(shown[index]?.main)}`)
  throw new Error(`the devices did not converge within ${String(ms)} ms:\n${each.join('\n')}`)
}

/** Paragraphs that equal `wanted`. */
export function are(wanted: string[]): (paragraphs: string[]) => boolean {
  return (paragraphs) => isDeepStrictEqual(paragraphs, wanted)
}

/** Paragraphs that equal one of `wanted`. */
export function areOneOf(...wanted: string[][]): (paragraphs: string[]) => boolean {
  return (paragraphs) => wanted.some((each) => isDeepStrictEqual(paragraphs, each))
}

function linkKey(dialling: HarnessDevice, dialled: HarnessDevice): string {
  return `${dialling.name}>${dialled.name}`
}
