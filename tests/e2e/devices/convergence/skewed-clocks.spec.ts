// Devices whose wall clocks differ converge (Taiga #1064, D3185): a claim's time is its author's clock, and a device
// holds it until that time plus the longest time on its own clock (D3065), and no longer than the longest time after
// it came, on the monotonic clock (D3164's "Clock skew"). A clock behind by more than the longest time has claims that
// never hold on the others: a known limit, until Taiga #1108 gives the kernel a rule for it.
import { test, expect } from '../harness/fixtures.js'
import { LONGEST_SECONDS, START, are, converge, startMesh, type Mesh } from '../harness/convergence.js'
import type { HarnessDevice } from '../harness/devices.js'
import type { ScriptedWindow } from '../harness/scripted-window.js'

const [FIRST = '', SECOND = '', THIRD = ''] = START

/** Ana's and Ben's devices, Ana's clock set `offset` seconds off, and a window on each with its caret at the end of
 *  the first paragraph. */
async function skewed(devices: Parameters<typeof startMesh>[0], offset: number): Promise<[Mesh, HarnessDevice, ScriptedWindow, ScriptedWindow]> {
  const mesh = await startMesh(devices, 2, [[1, 0]], (device) => {
    if (device.author === 'Ana') device.clockOffset = offset
  })
  const [ana, ben] = mesh.devices
  if (!ana || !ben) throw new Error('two devices')
  const anaWindow = await mesh.open(ana)
  const benWindow = await mesh.open(ben)
  await Promise.all([anaWindow.caretAtEndOf(0), benWindow.caretAtEndOf(0)])
  return [mesh, ana, anaWindow, benWindow]
}

/** Whether `window` was last told that someone else holds words (D3107): what its marks show now. */
function seesHeld(window: ScriptedWindow): boolean {
  const last = window.events.findLast((event) => event.event === 'held')
  return !!last && (last.data as { items: unknown[] }).items.length > 0
}

/** Whether `window` was ever told that someone else holds words. */
function everSawHeld(window: ScriptedWindow): boolean {
  return window.events.some((event) => event.event === 'held' && (event.data as { items: unknown[] }).items.length > 0)
}

for (const offset of [30, -5]) {
  test(`A clock ${String(Math.abs(offset))} s ${offset > 0 ? 'ahead' : 'behind'}: its claims hold on the other device, and both converge`, async ({ devices }) => {
    const [mesh, , anaWindow, benWindow] = await skewed(devices, offset)
    try {
      expect((await anaWindow.type(' red')).refused).toBeNull()
      await expect.poll(() => seesHeld(benWindow), { message: "Ben sees Ana's words held", timeout: 5_000 }).toBe(true)
      expect((await benWindow.type(' blue')).refused, "Ben's key in her words is refused as held").toBe('locked')
      anaWindow.close()
      await converge(mesh, are([`${FIRST} red`, SECOND, THIRD]))
      await benWindow.caretAtEndOf(0)
      expect((await benWindow.type(' blue')).refused).toBeNull()
      benWindow.close()
      await converge(mesh, are([`${FIRST} red blue`, SECOND, THIRD]))
    } finally {
      await mesh.down()
    }
  })
}

test("A claim from a clock ahead whose release is lost: its mark ends the longest time after it came, but the other device's keys stay refused until it ends by its author's clock (Taiga #1108)", async ({ devices }) => {
  const [mesh, ana, anaWindow, benWindow] = await skewed(devices, 30)
  const [, ben] = mesh.devices
  if (!ben) throw new Error('two devices')
  try {
    const claimed = Date.now()
    expect((await anaWindow.type(' red')).refused).toBeNull()
    await expect.poll(() => seesHeld(benWindow), { message: "Ben sees Ana's words held", timeout: 5_000 }).toBe(true)
    // Her release is lost on its way, while the connection stays up.
    const link = mesh.link(ben, ana)
    link.toDialling.hold('locks')
    anaWindow.close()
    await expect.poll(() => seesHeld(benWindow), { message: 'the mark ends', timeout: (LONGEST_SECONDS + 4) * 1000 }).toBe(false)
    const markedFor = (Date.now() - claimed) / 1000
    expect(markedFor, 'marked until the longest time had passed').toBeGreaterThan(LONGEST_SECONDS - 2)
    // On Ben's wall clock her claim lasts until her time, 30 s ahead, plus the longest time: 40 s from now.
    expect((await benWindow.type(' blue')).refused, 'his key is still refused, with no mark to say why').toBe('locked')
    link.toDialling.release()
    await converge(mesh, are([`${FIRST} red`, SECOND, THIRD]))
    await benWindow.caretAtEndOf(0)
    expect((await benWindow.type(' blue')).refused).toBeNull()
    benWindow.close()
    await converge(mesh, are([`${FIRST} red blue`, SECOND, THIRD]))
  } finally {
    await mesh.down()
  }
})

test('A clock behind by more than the longest time: its claims never hold on the other device (Taiga #1108), and both converge all the same', async ({ devices }) => {
  const [mesh, , anaWindow, benWindow] = await skewed(devices, -30)
  try {
    expect((await anaWindow.type(' red')).refused).toBeNull()
    // Ben's device takes her claim as over already when it comes, so his key goes in among her words.
    const typed = await benWindow.type(' blue')
    expect(typed.text.length, "Ben's first key is taken").toBeGreaterThan(0)
    expect(everSawHeld(benWindow), "Ben never sees Ana's words held").toBe(false)
    anaWindow.close()
    benWindow.close()
    // Ben's caret was placed before she typed, so his words may sort before hers.
    await converge(mesh, (paragraphs) => paragraphs[0]?.startsWith(FIRST) === true && paragraphs[0].includes(' red'))
  } finally {
    await mesh.down()
  }
})
