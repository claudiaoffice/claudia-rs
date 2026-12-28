// Devices that share a document again after the last place that has it was removed (E18.14, Taiga #1246): whoever wrote meanwhile, and
// whichever way they meet, they converge, and no word is lost.
import { expect, test } from '../harness/fixtures.js'
import { START, are, areOneOf, converge, startMesh } from '../harness/convergence.js'
import type { HarnessDevice } from '../harness/devices.js'
import type { ScriptedWindow } from '../harness/scripted-window.js'
import { removePlaces } from '../harness/sending.js'

const [FIRST = '', SECOND = '', THIRD = ''] = START

/** The person of `window` writes `text` at the end of the paragraph `index`, and their session ends. */
async function writes(window: ScriptedWindow, index: number, text: string): Promise<void> {
  await window.caretAtEndOf(index)
  expect((await window.type(text)).refused).toBeNull()
  // Reading the text ends the session.
  await window.texts()
}

async function isApart(window: ScriptedWindow): Promise<void> {
  await expect.poll(() => window.isApart, { message: 'the window is told it is apart', timeout: 10_000 }).toBe(true)
}

async function waitsForNobody(window: ScriptedWindow): Promise<void> {
  await expect.poll(() => !window.isApart && !window.isConnected, { message: 'the window waits for nobody', timeout: 10_000 }).toBe(true)
}

for (const sender of ['Ana', 'Ben']) {
  test(`[must not break: E18.14] ${sender} sends the document again after Ana removed Ben's device, and both wrote`, async ({ devices }) => {
    const mesh = await startMesh(devices, 2, [[1, 0]])
    const [ana, ben] = mesh.devices as [HarnessDevice, HarnessDevice]
    try {
      await mesh.link(ben, ana).cut()
      const [anas, bens] = [await mesh.open(ana), await mesh.open(ben)]
      await Promise.all([isApart(anas), isApart(bens)])
      await writes(anas, 0, ' apart')
      await removePlaces(ana)
      await waitsForNobody(anas)
      await Promise.all([writes(anas, 0, ' and alone'), writes(bens, 1, ' apart')])
      await mesh.link(ben, ana).back()

      if (sender === 'Ana') await ana.connectTo(ben, mesh.doc)
      else await ben.connectTo(ana, mesh.doc)
      await converge(mesh, are([`${FIRST} apart and alone`, SECOND, THIRD]))
      for (const window of [anas, bens]) await expect.poll(() => window.wasSent('offline_branch'), { timeout: 10_000 }).toBe(true)
      expect(await anas.texts()).toEqual([`${FIRST} apart and alone`, SECOND, THIRD])
      expect(await bens.texts()).toEqual([FIRST, `${SECOND} apart`, THIRD])
      for (const window of [anas, bens]) window.close()
    } finally {
      await mesh.down()
    }
  })
}

test("Ana removed Ben's device and shares with Cleo, who has the document from Ben and went on with him", async ({ devices }) => {
  const mesh = await startMesh(devices, 3, [
    [1, 0],
    [2, 1],
  ])
  const [ana, ben, cleo] = mesh.devices as [HarnessDevice, HarnessDevice, HarnessDevice]
  try {
    await removePlaces(ana)
    const [anas, bens, cleos] = [await mesh.open(ana), await mesh.open(ben), await mesh.open(cleo)]
    await waitsForNobody(anas)
    await Promise.all([writes(anas, 0, ' alone'), writes(bens, 1, ' with Cleo'), writes(cleos, 2, ' with Ben')])
    await converge({ devices: [ben, cleo], doc: mesh.doc }, are([FIRST, `${SECOND} with Cleo`, `${THIRD} with Ben`]))
    await ana.connectTo(cleo, mesh.doc)
    // Nobody was apart: every word is in the document of all three.
    const all = [`${FIRST} alone`, `${SECOND} with Cleo`, `${THIRD} with Ben`]
    await converge(mesh, are(all))
    for (const window of [anas, bens, cleos]) {
      expect(await window.texts()).toEqual(all)
      window.close()
    }
  } finally {
    await mesh.down()
  }
})

test('Both removed the other, wrote at the same place, and share the document again', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = mesh.devices as [HarnessDevice, HarnessDevice]
  try {
    await Promise.all([removePlaces(ana), removePlaces(ben)])
    const windows = [await mesh.open(ana), await mesh.open(ben)] as const
    await Promise.all(windows.map(waitsForNobody))
    await Promise.all([writes(windows[0], 0, ' one'), writes(windows[1], 0, ' two')])
    await ana.connectTo(ben, mesh.doc)
    await converge(mesh, areOneOf([`${FIRST} one two`, SECOND, THIRD], [`${FIRST} two one`, SECOND, THIRD]))
    for (const window of windows) window.close()
  } finally {
    await mesh.down()
  }
})
