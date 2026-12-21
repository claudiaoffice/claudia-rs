// Two virtual machines, each running claudia, type in one document (Taiga #1106): Ana's claudia in VM A and Ben's in
// VM B, on one private network, each listening on its address there and dialling the other's (D3160). The test runs on
// the host with a window on each VM's claudia, and cuts the network between the VMs and mends it, as a cable pulled out
// and put back. `tests/vm/README.md` says how to set the VMs up; `tests/vm/vms.sh check` runs it.
//
// The VMs' claudias keep their lock settings' defaults (idle time 5 s), and keep every document the test makes: each
// run makes a new one.
import { test as base, expect } from '../harness/fixtures.js'
import { ComposesWindow, POLL, SHOW_MS } from '../harness/composes-window.js'
import { CONNECTED, FAR_AWAY, FOX, NOT_CONNECTED, NOT_CONNECTED_BAR, WITHIN_5_SECONDS, WITHIN_A_SECOND, drawWithin } from '../harness/two-devices.js'
import { Vms } from '../harness/vms.js'

const RED_FOX = 'The quick brown red fox jumps over the lazy dog'

/** What is left of 5 seconds from `start`: at least a tenth of a second, as a poll's timeout of 0 would wait forever. */
function leftOf(start: number): number {
  return Math.max(WITHIN_5_SECONDS - (Date.now() - start), WITHIN_A_SECOND / 10)
}

const test = base.extend<{ vms: Vms }>({
  // eslint-disable-next-line no-empty-pattern -- Playwright Test reads a fixture's needs from this pattern, and it needs none
  vms: async ({}, use) => {
    const vms = Vms.fromEnvironment()
    try {
      // A run that failed while the network was cut leaves it cut.
      await vms.mend()
      await vms.open()
      await use(vms)
    } finally {
      try {
        await vms.mend()
      } finally {
        await vms.close()
      }
    }
  },
})

test('Two VMs type in one document, are told when the network between them breaks, and catch up once it is back', async ({ vms, openWindow }) => {
  // B is given the file rather than getting its first replica from A (D3190): with both devices dialling, typing on
  // both at once after a first replica never reaches the other (Taiga #1202).
  const doc = await test.step('Ana creates the document on A, and B is given its file', async () => {
    const created = await ComposesWindow.create(await openWindow(vms.ana), 'two vms', "Ana's window")
    await created.write(FOX, FAR_AWAY)
    await created.close()
    await vms.copyDocument(created.doc)
    return created.doc
  })
  const anaWindow = await ComposesWindow.open(await openWindow(vms.ana), doc, "Ana's window")
  const benWindow = await ComposesWindow.open(await openWindow(vms.ben), doc, "Ben's window")
  const both = [anaWindow, benWindow]
  await drawWithin(both, [FOX, FAR_AWAY], SHOW_MS)
  for (const window of both) {
    await expect.poll(() => window.indicator(), { message: `${window.name}'s indicator`, timeout: SHOW_MS, intervals: POLL }).toBe(CONNECTED)
  }

  const typed = [RED_FOX, `${FAR_AWAY}!`]
  await test.step('Both type at once, in different paragraphs, and each sees the other\'s words and held words', async () => {
    await anaWindow.caretAfter('brown')
    await benWindow.caretAfter('away')
    await Promise.all([anaWindow.type(' red'), benWindow.type('!')])
    await drawWithin(both, typed, WITHIN_A_SECOND)
    // Shown while each one's lock holds, before the idle time has passed.
    await expect.poll(() => benWindow.marksHeldAround('brown red', 'Held by Ana'), { message: "Ben's window marks Ana's words", timeout: WITHIN_A_SECOND, intervals: POLL }).toBe(true)
    await expect.poll(() => anaWindow.marksHeldAround('away!', 'Held by Ben'), { message: "Ana's window marks Ben's words", timeout: WITHIN_A_SECOND, intervals: POLL }).toBe(true)
    for (const window of both) {
      await window.settle()
      await expect.poll(() => window.marksHeld(), { message: `${window.name}'s marks go once the idle time passed`, timeout: SHOW_MS, intervals: POLL }).toBe(false)
    }
  })

  await test.step('Each sees the other\'s caret, with their name', async () => {
    await anaWindow.caretAfter('lazy')
    await benWindow.caretAfter('Far')
    await expect.poll(() => benWindow.showsCaretAfter('Ana', 'lazy'), { message: "Ben's window draws Ana's caret", timeout: WITHIN_A_SECOND, intervals: POLL }).toBe(true)
    await expect.poll(() => anaWindow.showsCaretAfter('Ben', 'Far'), { message: "Ana's window draws Ben's caret", timeout: WITHIN_A_SECOND, intervals: POLL }).toBe(true)
  })

  await test.step('The network breaks: both windows say so within 5 seconds (D3164)', async () => {
    const broke = Date.now()
    await vms.cut()
    const left = () => leftOf(broke)
    for (const window of both) {
      await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: left(), intervals: POLL }).toBe(NOT_CONNECTED_BAR)
      await expect.poll(() => window.indicator(), { message: `${window.name}'s indicator`, timeout: left(), intervals: POLL }).toBe(NOT_CONNECTED)
      await expect.poll(() => window.peerCarets(), { message: `${window.name} draws the other's caret`, timeout: left(), intervals: POLL }).toEqual([])
    }
  })

  const apart = [RED_FOX, `${FAR_AWAY}!?`]
  await test.step('Ben writes on while apart', async () => {
    await benWindow.caretAfter('away!')
    await benWindow.type('?')
    await benWindow.settle()
    await drawWithin([benWindow], apart, WITHIN_A_SECOND)
    expect(await anaWindow.paragraphs(), "Ana's window, apart").toEqual(typed)
  })

  await test.step('The network is back: within 5 seconds both are connected, see each other and draw what Ben wrote', async () => {
    const back = Date.now()
    await vms.mend()
    const left = () => leftOf(back)
    for (const [window, other] of [[anaWindow, 'Ben'], [benWindow, 'Ana']] as const) {
      await expect.poll(() => window.bar(), { message: `${window.name}'s bar`, timeout: left(), intervals: POLL }).toBe('')
      await expect.poll(() => window.indicator(), { message: `${window.name}'s indicator`, timeout: left(), intervals: POLL }).toBe(CONNECTED)
      await expect.poll(() => window.paragraphs(), { message: `${window.name} draws`, timeout: left(), intervals: POLL }).toEqual(apart)
      await expect
        .poll(async () => (await window.peerCarets()).map((caret) => caret.name), { message: `${window.name} draws ${other}'s caret`, timeout: left(), intervals: POLL })
        .toEqual([other])
    }
    for (const window of both) expect(await window.alsoWrote(), `${window.name}'s notes`).toEqual([])
  })
})
