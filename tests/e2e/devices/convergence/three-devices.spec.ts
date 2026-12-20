// Three devices converge (Taiga #1064): steps typed at once on every device reach every other, also through a device
// in between, which passes on what it was sent (P2P design, decision 7).
import { test, expect } from '../harness/fixtures.js'
import { CHAIN, START, TRIANGLE, are, converge, startMesh, type Dials, type Mesh } from '../harness/convergence.js'

/** Each device's author types a few words at the end of their own paragraph, all three at once. */
async function everyoneTypes(mesh: Mesh): Promise<void> {
  const windows = await Promise.all(mesh.devices.map((device) => mesh.open(device)))
  await Promise.all(
    windows.map(async (window, index) => {
      await window.caretAtEndOf(index)
      expect((await window.type(` and ${window.name.split("'")[0] ?? ''} again`)).refused).toBeNull()
    }),
  )
  for (const window of windows) window.close()
}

const TYPED = START.map((paragraph, index) => `${paragraph} and ${['Ana', 'Ben', 'Cleo'][index] ?? ''} again`)

for (const [name, dials] of [
  ['every pair of devices connected', TRIANGLE],
  ['a chain, where Ben passes on what Ana and Cleo write', CHAIN],
] as [string, Dials][]) {
  test(`Three devices typing at once converge: ${name}`, async ({ devices }) => {
    const mesh = await startMesh(devices, 3, dials)
    try {
      await everyoneTypes(mesh)
      await converge(mesh, are(TYPED))
    } finally {
      await mesh.down()
    }
  })
}
