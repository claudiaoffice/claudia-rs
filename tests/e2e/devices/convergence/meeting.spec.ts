// Devices that meet again after being apart converge (Taiga #1064): the meeting decides on the two first haves of the
// connection (Q3, D3182), so what a device types between reconnecting and caught up merges with the rest of its offline
// work. With three devices each connection has first haves of its own: Q3's limit, which these tests show as it is
// until Taiga #1118 decides it.
import { test, expect } from '../harness/fixtures.js'
import { CHAIN, START, are, areOneOf, converge, startMesh } from '../harness/convergence.js'

const [FIRST = '', SECOND = '', THIRD = ''] = START

test('What a device types between reconnecting and caught up merges with its offline work', async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = mesh.devices
  if (!ana || !ben) throw new Error('two devices')
  try {
    const link = mesh.link(ben, ana)
    await link.cut()
    const window = await mesh.open(ana)
    await expect.poll(() => window.isApart, { message: 'Ana is told she is apart', timeout: 10_000 }).toBe(true)
    await window.caretAtEndOf(0)
    expect((await window.type(' alone')).refused).toBeNull()
    // Back, Ben's caught up is held from Ana: she has his first have, but is not caught up while she types on.
    link.toDialling.hold('caughtUp')
    await link.back()
    await expect.poll(() => link.toDialling.heldCount, { message: "Ben's caught up is held", timeout: 10_000 }).toBeGreaterThan(0)
    expect((await window.type(' and on')).refused).toBeNull()
    link.toDialling.release()
    window.close()
    await converge(mesh, are([`${FIRST} alone and on`, SECOND, THIRD]))
    expect(window.wasSent('offline_branch'), 'Ana is told of no work kept apart').toBe(false)
  } finally {
    await mesh.down()
  }
})

test('Two ends of a chain that each wrote alone while the middle was down: the first to meet it merges, the other keeps its work on its branch (Q3\'s limit, Taiga #1118)', async ({ devices }) => {
  const mesh = await startMesh(devices, 3, CHAIN)
  const [ana, ben, cleo] = mesh.devices
  if (!ana || !ben || !cleo) throw new Error('three devices')
  try {
    await ben.kill()
    const [anaWindow, cleoWindow] = await Promise.all([mesh.open(ana), mesh.open(cleo)])
    const windows = [anaWindow, cleoWindow]
    await Promise.all(windows.map((window) => expect.poll(() => window.isApart, { message: `${window.name} is apart`, timeout: 10_000 }).toBe(true)))
    await anaWindow.caretAtEndOf(0)
    await cleoWindow.caretAtEndOf(2)
    await Promise.all([anaWindow.type(' by Ana'), cleoWindow.type(' by Cleo')])
    await ben.start()
    await mesh.connected(ben)
    // Ben wrote nothing, yet the end that meets him second finds the first end's steps in his first have: both wrote.
    await converge(mesh, areOneOf([`${FIRST} by Ana`, SECOND, THIRD], [FIRST, SECOND, `${THIRD} by Cleo`]))
    await expect
      .poll(() => windows.filter((window) => window.wasSent('offline_branch')).length, { message: 'one end is told its work is kept apart', timeout: 10_000 })
      .toBe(1)
    for (const window of windows) window.close()
  } finally {
    await mesh.down()
  }
})
