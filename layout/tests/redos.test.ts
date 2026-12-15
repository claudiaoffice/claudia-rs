/**
 * SEC-43: the patterns that read a document's attribute values take time linear in the value's length. CodeQL found
 * them quadratic (alerts 1–10); 40 000 tabs in a CSS length took a second, 80 000 `=` in Base64 three.
 */
import { describe, expect, it } from 'vitest'
import { fromBase64 } from '../src/bytes'
import { parseFamilies } from '../src/fonts/resolve'
import { length } from '../src/svg/geometry'
import { boxDecorationFromCss, parseColor } from '../src/text/css'
import { cssLengthToMpt } from '../src/units'

const N = 200_000
const tabs = '\t'.repeat(N)
const fast = (work: () => unknown) => {
  const started = performance.now()
  work()
  return performance.now() - started
}

describe('a long hostile value is read in linear time (SEC-43)', () => {
  it.each([
    ['Base64 padding', () => fromBase64('='.repeat(N) + 'x')],
    ['a CSS length', () => cssLengthToMpt('.0' + tabs + 'x', 10000)],
    ['an SVG length', () => length('.0' + tabs + 'x', { fontSize: 16, width: 100, height: 100 }, 'x')],
    ['an rgb() colour', () => parseColor('rgb(' + tabs)],
    ['an rgb() colour with arguments', () => parseColor('rgb(1' + tabs + '2' + tabs + '3' + tabs + ')')],
    ['a border', () => boxDecorationFromCss({ 'border-top': '!\tsolid\t' + '\t\t'.repeat(N) + '\n!' }, 10000)],
    ['a font-family', () => parseFamilies('+' + tabs + ',' + tabs)],
  ])('%s', (_, work) => {
    expect(fast(work)).toBeLessThan(500)
  })
})

describe('the rewritten patterns read what they read before', () => {
  it('Base64 with and without padding', () => {
    expect([...fromBase64('aGk=')!]).toEqual([104, 105])
    expect([...fromBase64('aGk')!]).toEqual([104, 105])
    expect([...fromBase64(' a G k = = ')!]).toEqual([104, 105])
  })
  it('lengths with white space', () => {
    expect(cssLengthToMpt(' 12pt ', 10000)).toBe(12000)
    expect(cssLengthToMpt('1.5 em', 10000)).toBe(15000)
    expect(cssLengthToMpt('3.', 10000)).toBeNull()
    expect(length(' 2.5e1 px ', { fontSize: 16, width: 100, height: 100 }, 'x')).toBe(25)
  })
  it('colours with spaces, commas and a slash', () => {
    expect(parseColor('rgb( 1 , 2 , 3 )')).toEqual({ r: 1, g: 2, b: 3, a: 255 })
    expect(parseColor('rgb(1 2 3 / 0.5)')).toMatchObject({ r: 1, g: 2, b: 3 })
  })
  it('a border', () => {
    expect(boxDecorationFromCss({ 'border-top': ' 1pt  solid  #ff0000 ' }, 10000).border.top).toEqual({
      width: 1000,
      color: { r: 255, g: 0, b: 0, a: 255 },
      style: 'solid',
    })
  })
  it('font families with quotes and commas in them', () => {
    expect(parseFamilies(`"A, B" , 'C',D  E,,`)).toEqual(['A, B', 'C', 'D E'])
  })
})
