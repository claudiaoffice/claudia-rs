// How Claudia says a size (E3.13): one formatter, the number written for the App Language.
import { describe, expect, it } from 'vitest'
import { megabytesNumber, sizeWords } from '../app/lib/sizes'

const MB = 1024 * 1024
const GB = 1024 * MB

describe('a size in words', () => {
  it('is MB below a GB, with one decimal below 10 MB, and GB above', () => {
    expect([0, 5000, 1.2 * MB, 9.94 * MB, 140.4 * MB, 1023 * MB, GB, 1.5 * GB, 2 * GB].map((n) => sizeWords(n, undefined, 'en'))).toEqual([
      '0 MB',
      '0.1 MB',
      '1.2 MB',
      '9.9 MB',
      '140 MB',
      '1023 MB',
      '1 GB',
      '1.5 GB',
      '2 GB',
    ])
  })

  it('writes the number as the App Language does', () => {
    expect(sizeWords(1.5 * GB, undefined, 'de')).toBe('1,5 GB')
    expect(megabytesNumber(0.4 * MB, 'de')).toBe('0,4')
    expect(megabytesNumber(0, 'de')).toBe('0')
  })
})
