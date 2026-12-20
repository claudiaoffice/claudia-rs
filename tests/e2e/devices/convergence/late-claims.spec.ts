// Claims on the same words, typed at once on two devices, converge (Taiga #1064): also when one device's claim reaches
// the other only after that one claimed the same words and typed, so that the step typed under the claim that lost
// waits, pending, until the claim that won is released (D3063, D3120).
import { test, expect } from '../harness/fixtures.js'
import { START, areOneOf, converge, startMesh } from '../harness/convergence.js'

const [FIRST = '', ...REST] = START
/** The document once Ana typed " red" and Ben " blue" at the end of its first paragraph, in either order. */
const RED_AND_BLUE = areOneOf([`${FIRST} red blue`, ...REST], [`${FIRST} blue red`, ...REST])

test('Two devices typing at once in the same words converge, and a character typed after the claim lost is refused as held', async ({ devices }) => {
  // The key pressed after one's own words lost the race is refused as not found today, and the web client drops it.
  test.fail(true, 'Taiga #1200')
  const mesh = await startMesh(devices, 2, [[1, 0]])
  try {
    const windows = await Promise.all(mesh.devices.map((device) => mesh.open(device)))
    await Promise.all(windows.map((window) => window.caretAtEndOf(0)))
    const [red, blue] = await Promise.all(windows.map((window, index) => window.type(index === 0 ? ' red' : ' blue')))
    if (!red || !blue) throw new Error('two windows typed')
    // D3120's race: a key pressed before the window heard that the words are held is refused as held, and taken back.
    for (const typed of [red, blue]) expect([null, 'locked']).toContain(typed.refused)
    for (const window of windows) window.close()
    await converge(mesh, areOneOf([`${FIRST}${red.text}${blue.text}`, ...REST], [`${FIRST}${blue.text}${red.text}`, ...REST]))
  } finally {
    await mesh.down()
  }
})

test("A claim that reaches the other device late leaves the step typed under the claim that lost pending, and the devices converge", async ({ devices }) => {
  const mesh = await startMesh(devices, 2, [[1, 0]])
  const [ana, ben] = mesh.devices
  if (!ana || !ben) throw new Error('two devices')
  try {
    const link = mesh.link(ben, ana)
    const anaWindow = await mesh.open(ana)
    const benWindow = await mesh.open(ben)
    await Promise.all([anaWindow.caretAtEndOf(0), benWindow.caretAtEndOf(0)])
    // Ana's claim, and what she types under it, reach Ben only once he has claimed the same words and typed; his reach
    // her only then too.
    for (const way of [link.toDialling, link.toDialled]) {
      way.hold('locks')
      way.hold('steps')
    }
    expect((await anaWindow.type(' red')).refused).toBeNull()
    expect((await benWindow.type(' blue')).refused).toBeNull()
    expect(link.toDialling.heldCount, "Ana's claim is held back").toBeGreaterThan(0)
    link.toDialling.release()
    link.toDialled.release()
    await converge(mesh, RED_AND_BLUE)
    const toldToWait = [anaWindow, benWindow].filter((window) => window.wasSent('waiting')).map((window) => window.name)
    expect(toldToWait, 'only the window whose claim lost is told its words wait').toHaveLength(1)
    anaWindow.close()
    benWindow.close()
  } finally {
    await mesh.down()
  }
})
