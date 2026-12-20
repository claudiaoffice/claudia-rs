// Devices converge across restarts (Taiga #1064): a device killed while its author types, as a crash, keeps what was
// typed once started again (D3095); a device stopped while the other types catches up once started again; and the
// device in the middle of a chain passes on again once it is back.
import { test, expect } from '../harness/fixtures.js'
import { CHAIN, START, are, converge, startMesh, type Mesh } from '../harness/convergence.js'
import type { HarnessDevice } from '../harness/devices.js'

const [FIRST = '', SECOND = '', THIRD = ''] = START

/** One device's author types `words` at the end of paragraph `index`, then closes the window. */
async function types(mesh: Mesh, device: HarnessDevice, index: number, words: string): Promise<void> {
  const window = await mesh.open(device)
  await window.caretAtEndOf(index)
  expect((await window.type(words)).refused).toBeNull()
  window.close()
}

function devicesOf(mesh: Mesh): HarnessDevice[] & { 0: HarnessDevice; 1: HarnessDevice } {
  const all = mesh.devices
  if (!all[0] || !all[1]) throw new Error('two devices at least')
  return all as HarnessDevice[] & { 0: HarnessDevice; 1: HarnessDevice }
}

test('A device killed while its author types keeps what was typed once started again, and both converge', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [, ben] = devicesOf(mesh)
  try {
    const window = await mesh.open(ben)
    await window.caretAtEndOf(1)
    expect((await window.type(' typed')).refused).toBeNull()
    // Killed within the session's idle time: its step is not made yet, only journaled.
    await ben.kill()
    await ben.start()
    await mesh.connected(ben)
    await converge(mesh, are([FIRST, `${SECOND} typed`, THIRD]))
  } finally {
    await mesh.down()
  }
})

test('A device stopped while the other types catches up once started again', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = devicesOf(mesh)
  try {
    expect(await ana.stop()).toBe(0)
    await types(mesh, ben, 1, ' alone')
    await ana.start()
    await mesh.connected(ana)
    await converge(mesh, are([FIRST, `${SECOND} alone`, THIRD]))
  } finally {
    await mesh.down()
  }
})

test('The device in the middle of a chain, killed and started again, passes on what one end wrote meanwhile', async ({ devices }) => {
  const mesh = await startMesh(devices, 3, CHAIN)
  const [ana, ben, cleo] = devicesOf(mesh)
  if (!cleo) throw new Error('three devices')
  try {
    await ben.kill()
    const window = await mesh.open(ana)
    await expect.poll(() => window.isApart, { message: 'Ana is told she is apart', timeout: 10_000 }).toBe(true)
    await window.caretAtEndOf(0)
    expect((await window.type(' by Ana')).refused).toBeNull()
    window.close()
    await ben.start()
    await mesh.connected(ben)
    await converge(mesh, are([`${FIRST} by Ana`, SECOND, THIRD]))
  } finally {
    await mesh.down()
  }
})
