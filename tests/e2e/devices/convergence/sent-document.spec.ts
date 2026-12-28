// A document sent from one device to another (E18.14): both dial each other, as places do, and both type at once right after
// it came, on a connection that is minutes old at most (Taiga #1202).
import { expect, test } from '../harness/fixtures.js'
import { IDLE_SECONDS, LONGEST_SECONDS, are, converge } from '../harness/convergence.js'
import { allAreUsers, comeIn, inviteTo } from '../harness/inviting.js'
import { ScriptedWindow } from '../harness/scripted-window.js'

const SETTINGS = `format = 1\n[locks]\nidle = ${String(IDLE_SECONDS)}\nlongest = ${String(LONGEST_SECONDS)}\nradius = 3\n`

test('[must not break: E18.14] After Ana sent her document, what both type at once reaches both', async ({ devices }) => {
  const [ana, ben] = [devices.make(), devices.make()]
  for (const device of [ana, ben]) {
    device.writeSettings(SETTINGS)
    await device.start()
  }
  const anas = await ScriptedWindow.open(ana, 'new', "Ana's window")
  await anas.caretAtEndOf(0)
  expect((await anas.type('Ana writes here\nBen writes here')).refused).toBeNull()
  const code = await inviteTo(ana, anas.doc, ben.author)
  await ana.connectTo(ben, anas.doc)
  await comeIn(ben, anas.doc, code)
  await allAreUsers([ana, ben], anas.doc)
  const bens = await ScriptedWindow.open(ben, anas.doc, "Ben's window")
  await converge({ devices: [ana, ben], doc: anas.doc }, are(['Ana writes here', 'Ben writes here']))

  await Promise.all([anas.caretAtEndOf(0), bens.caretAtEndOf(1)])
  const typed = await Promise.all([anas.type(' first'), bens.type(' too')])
  expect(typed.map((each) => each.refused)).toEqual([null, null])
  await converge({ devices: [ana, ben], doc: anas.doc }, are(['Ana writes here first', 'Ben writes here too']))
  // And again, on the connection as it is.
  await Promise.all([anas.caretAtEndOf(0), bens.caretAtEndOf(1)])
  await Promise.all([anas.type('.'), bens.type('.')])
  await converge({ devices: [ana, ben], doc: anas.doc }, are(['Ana writes here first.', 'Ben writes here too.']))
  anas.close()
  bens.close()
})
