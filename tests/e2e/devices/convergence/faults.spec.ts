// Devices converge across a faulty network (Taiga #1064): frames delayed, frames of one kind held back while the others
// pass, so that steps, claims and acknowledgements arrive in another order than sent, a frame lost, and a link cut and
// back while one device types alone.
import { test, expect } from '../harness/fixtures.js'
import { START, TRIANGLE, are, converge, startMesh, type Mesh } from '../harness/convergence.js'
import type { HarnessDevice } from '../harness/devices.js'

const [FIRST = '', SECOND = '', THIRD = ''] = START

/** Each device's author types `words` at the end of their own paragraph, all at once, then closes the window. */
async function everyoneTypes(mesh: Mesh, words: string): Promise<void> {
  await Promise.all(
    mesh.devices.map(async (device, index) => {
      const window = await mesh.open(device)
      await window.caretAtEndOf(index)
      expect((await window.type(words)).refused).toBeNull()
      window.close()
    }),
  )
}

/** One device's author types `words` at the end of paragraph `index`, then closes the window. */
async function types(mesh: Mesh, device: HarnessDevice, index: number, words: string): Promise<void> {
  const window = await mesh.open(device)
  await window.caretAtEndOf(index)
  expect((await window.type(words)).refused).toBeNull()
  window.close()
}

function devicesOf(mesh: Mesh): [HarnessDevice, HarnessDevice, HarnessDevice | undefined] {
  const [ana, ben, cleo] = mesh.devices
  if (!ana || !ben) throw new Error('two devices at least')
  return [ana, ben, cleo]
}

test('Three devices converge when every frame between them is delayed', async ({ devices }) => {
  const mesh = await startMesh(devices, 3, TRIANGLE)
  const [ana, ben, cleo] = devicesOf(mesh)
  if (!cleo) throw new Error('three devices')
  try {
    for (const link of [mesh.link(ben, ana), mesh.link(cleo, ana), mesh.link(cleo, ben)]) {
      link.toDialled.delay(250)
      link.toDialling.delay(150)
    }
    await everyoneTypes(mesh, ' again')
    await converge(mesh, are(START.map((paragraph) => `${paragraph} again`)))
  } finally {
    await mesh.down()
  }
})

test("Three devices converge when one link holds back its steps while its claims and acknowledgements pass", async ({ devices }) => {
  const mesh = await startMesh(devices, 3, TRIANGLE)
  const [ana, ben, cleo] = devicesOf(mesh)
  if (!cleo) throw new Error('three devices')
  try {
    // Ana's steps reach Ben through Cleo first, and then again, late, on their own link.
    const link = mesh.link(ben, ana)
    link.toDialling.hold('steps')
    await everyoneTypes(mesh, ' again')
    await converge(mesh, are(START.map((paragraph) => `${paragraph} again`)))
    expect(link.toDialling.heldCount, "Ana's steps to Ben were held back").toBeGreaterThan(0)
    link.toDialling.release()
    await types(mesh, ana, 0, ' and on')
    await converge(mesh, are([`${FIRST} again and on`, `${SECOND} again`, `${THIRD} again`]))
  } finally {
    await mesh.down()
  }
})

test('Two devices converge when steps arrive before the claims they were typed under', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = devicesOf(mesh)
  try {
    const link = mesh.link(ben, ana)
    link.toDialling.hold('locks')
    await types(mesh, ana, 0, ' red')
    await converge(mesh, are([`${FIRST} red`, SECOND, THIRD]))
    link.toDialling.release()
    await types(mesh, ben, 0, ' blue')
    await converge(mesh, are([`${FIRST} red blue`, SECOND, THIRD]))
  } finally {
    await mesh.down()
  }
})

test('A step lost on its way on a connection that stays up is asked for again', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = devicesOf(mesh)
  try {
    const link = mesh.link(ben, ana)
    const taken = link.connectionsTaken
    link.toDialling.drop('steps')
    await types(mesh, ana, 0, ' one')
    // Her session's step goes out once her window closed: that frame is the one lost.
    await expect.poll(() => link.toDialling.dropped.get('steps'), { message: 'a frame of steps is lost', timeout: 10_000 }).toBe(1)
    await types(mesh, ana, 1, ' two')
    // Her next step waits at Ben's for the lost one, so his device asks her anew (Taiga #1201).
    await converge(mesh, are([`${FIRST} one`, `${SECOND} two`, THIRD]))
    expect(link.connectionsTaken, 'the same connection brought it').toBe(taken)
  } finally {
    await mesh.down()
  }
})

test('A link cut while one device types alone converges once it is back: the device that wrote merges its work', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = devicesOf(mesh)
  try {
    const link = mesh.link(ben, ana)
    await link.cut()
    const window = await mesh.open(ana)
    await expect.poll(() => window.isApart, { message: 'Ana is told she is apart', timeout: 10_000 }).toBe(true)
    await window.caretAtEndOf(0)
    expect((await window.type(' alone')).refused).toBeNull()
    window.close()
    await link.back()
    await converge(mesh, are([`${FIRST} alone`, SECOND, THIRD]))
  } finally {
    await mesh.down()
  }
})
