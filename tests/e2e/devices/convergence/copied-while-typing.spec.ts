// A copy of a file made while Ana typed, whose author meets Cleo while Ana is gone (Taiga #1211, D3228): the words Ana held
// are let go, so that what Ben wrote there shows on both devices, and they converge.
import { rmSync } from 'node:fs'
import { test, expect } from '../harness/fixtures.js'
import { START, are, converge, startMesh } from '../harness/convergence.js'
import { allAreUsers, comeIn, inviteTo } from '../harness/inviting.js'

const [FIRST = '', ...REST] = START

test("What Ben writes in the words Ana held in his copy shows on Cleo's device too, though Ana never comes back", async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, cleo] = mesh.devices
  if (!ana || !cleo) throw new Error('two devices')
  const ben = devices.make()
  try {
    // Ben has been a user of the document for a while, on a laptop that has no file of it any more.
    const code = await inviteTo(ana, mesh.doc, ben.author)
    await ben.start()
    await ana.connectTo(ben, mesh.doc)
    await comeIn(ben, mesh.doc, code)
    await allAreUsers([ana, cleo, ben], mesh.doc)
    expect(await ben.stop()).toBe(0)
    rmSync(ben.data, { recursive: true })
    // Ana types where Cleo's device does not hear of it, and is killed as she types.
    await mesh.link(cleo, ana).cut()
    const anaWindow = await mesh.open(ana)
    expect(anaWindow.isApart, 'Ana still types on main, holding her words').toBe(false)
    await anaWindow.caretAtEndOf(0)
    expect((await anaWindow.type(' unfinished')).refused).toBeNull()
    ben.copyDocumentFrom(ana, mesh.doc)
    await ana.kill()

    await ben.start()
    const benWindow = await mesh.open(ben)
    await expect.poll(() => benWindow.isApart, { message: 'Ben is apart', timeout: 10_000 }).toBe(true)
    await benWindow.caretAtEndOf(0)
    expect((await benWindow.type(' by Ben')).refused).toBeNull()
    expect((await benWindow.texts())[0]).toBe(`${FIRST} by Ben`)
    benWindow.close()
    expect(await ben.stop()).toBe(0)

    await ben.start()
    await ben.connectTo(cleo, mesh.doc)
    // Nothing is made until he signs in (D3188): neither his words merged nor hers let go.
    await mesh.connected(ben)
    await converge({ devices: [cleo, ben], doc: mesh.doc }, are([`${FIRST} by Ben`, ...REST]))
  } finally {
    await mesh.down()
  }
})
