// The box that holds a turned object (D1700): one function for print and the editor, digit for digit what the server's
// `claudia_core.turning` computes (D910, D1022). The server's table and its own cases are read from its source, so a
// change on either side that is not made on the other fails here.
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { sinMillionths } from '../src/display/angles'
import { turnedBounds, turnedExtent } from '../src/display/turning'
import { here } from './helpers'

const PYTHON = join(here, '..', '..', 'packages', 'claudia-core')
const pythonTable = (): number[] => {
  const source = readFileSync(join(PYTHON, 'src', 'claudia_core', 'turning.py'), 'utf8')
  const table = /SINE_MILLIONTHS: tuple\[int, \.\.\.\] = \(([^)]*)\)/.exec(source)
  if (!table) throw new Error('claudia_core/turning.py no longer has its SINE_MILLIONTHS table')
  return table[1]!.split(',').map((s) => s.trim().replace(/_/g, '')).filter(Boolean).map(Number)
}
/** The cases `test_turning.py` checks `turned_extent` with: `(w, h, rotation, (ew, eh))`. */
const pythonCases = (): [number, number, number, [number, number]][] => {
  const source = readFileSync(join(PYTHON, 'tests', 'test_turning.py'), 'utf8')
  return [...source.matchAll(/\((\d+), (\d+), (\d+), \((\d+), (\d+)\)\)/g)].map((m) => [Number(m[1]), Number(m[2]), Number(m[3]), [Number(m[4]), Number(m[5])]])
}

describe('the box that holds a turned object (D1700)', () => {
  it('uses the table of sines the server uses, digit for digit', () => {
    const table = pythonTable()
    expect(table).toHaveLength(91)
    table.forEach((value, degrees) => expect(sinMillionths(degrees)).toBe(value))
  })

  it('[must not break: E10.31] measures every case the server tests as the server does', () => {
    // The key risk of E10.31: print and the editor measure another box than the server, so a turned object is placed,
    // wrapped or cut by one rule on paper and by another on screen.
    const cases = pythonCases()
    expect(cases.length).toBeGreaterThanOrEqual(6)
    for (const [w, h, rotation, [ew, eh]] of cases) expect(turnedExtent(w, h, rotation)).toEqual({ w: ew, h: eh })
  })

  it('reads a turn modulo a whole turn, either way round', () => {
    expect(turnedExtent(300, 100, 450)).toEqual(turnedExtent(300, 100, 90))
    expect(turnedExtent(300, 100, -90)).toEqual({ w: 100, h: 300 })
    expect(turnedExtent(300, 100, 340)).toEqual(turnedExtent(300, 100, 20))
  })

  it('is the frame itself when upright or turned by half a turn', () => {
    const frame = { x: 10, y: 20, w: 300, h: 100 }
    expect(turnedBounds(frame, 0)).toEqual(frame)
    expect(turnedBounds(frame, 180)).toEqual(frame)
  })

  it('stands about the centre of the frame', () => {
    // 300 × 100 turned a quarter: 100 wide and 300 high about (160, 70)
    expect(turnedBounds({ x: 10, y: 20, w: 300, h: 100 }, 90)).toEqual({ x: 110, y: -80, w: 100, h: 300 })
  })

  it('is rounded outwards, so it never holds less than the turned frame', () => {
    // 300 × 100 at 30° reaches 309.8 × 236.6 about (150, 50): from -4.9 to 304.9 and from -68.3 to 168.3
    const box = turnedBounds({ x: 0, y: 0, w: 300, h: 100 }, 30)
    expect(box).toEqual({ x: -5, y: -69, w: 310, h: 238 })
    // a frame of odd size: its centre lies between two units
    expect(turnedBounds({ x: 0, y: 0, w: 101, h: 101 }, 90)).toEqual({ x: 0, y: 0, w: 101, h: 101 })
    // 100 × 101 a quarter turned: from -0.5 to 100.5 across, 0.5 to 100.5 down
    expect(turnedBounds({ x: 0, y: 0, w: 100, h: 101 }, 90)).toEqual({ x: -1, y: 0, w: 102, h: 101 })
  })
})
