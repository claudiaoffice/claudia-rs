// Get and Get all in Fonts… (E3.13 slice d, specs/fonts/fonts-get.feature; board fonts-11, panels A–C): the buttons of
// a row a font source has, the Get all line, and what a row says while it is got and when it cannot be got.
import { describe, expect, it } from 'vitest'
import { getAll, getName, gettingWords, rowActions, sourceNote, windowsNote, type FontGetting, type FontRow, type FontStatus } from '../app/lib/fonts-in-document'

const MB = 1024 * 1024

function row(family: string, status: FontStatus, more: Partial<FontRow> = {}): FontRow {
  return {
    family,
    status,
    written_with: null,
    here: [],
    stand_in: null,
    shown_with: [],
    screen_only: false,
    problem: null,
    used_by: [{ style: family.toLowerCase(), name: `${family} style`, sets: true, based_on: null }],
    on_server: false,
    stays_on_server: false,
    server_problem: null,
    came_with: null,
    source: null,
    source_size: null,
    windows_family: false,
    ...more,
  }
}

// The rows of the board's "report": Lato and Lora missing (on Google Fonts), Liberation Serif in Tinos (on the
// Liberation fonts), Calibri and Segoe UI in their same-width stand-ins (Microsoft's: no source has them).
const LATO = row('Lato', 'missing', { stand_in: 'Inter', source: 'Google Fonts', source_size: 1.2 * MB })
const LORA = row('Lora', 'missing', { stand_in: 'Fraunces', source: 'Google Fonts', source_size: 0.6 * MB })
const LIBERATION = row('Liberation Serif', 'stand-in', { stand_in: 'Tinos', source: 'the Liberation fonts', source_size: 1.1 * MB })
const CALIBRI = row('Calibri', 'stand-in', { stand_in: 'Carlito', windows_family: true })
const SEGOE = row('Segoe UI', 'stand-in', { stand_in: 'Selawik', windows_family: true })
const FRAUNCES = row('Fraunces', 'as-written', { on_server: true })
const REPORT = [FRAUNCES, LATO, LORA, LIBERATION, CALIBRI, SEGOE]

const getting = (more: Partial<FontGetting>): FontGetting => ({ family: 'Lato', source: 'Google Fonts', state: 'getting', done: 0, total: 1.2 * MB, ...more })

describe('Get on a row', () => {
  it('[must not break: E3.13] comes first on a row a font source has, for an editor, and on no other row', () => {
    // The key risk of Get in the page: a row a font source has offers no Get, or a row none has offers one.
    expect(rowActions(LATO, true)).toEqual(['get', 'replace', 'add-font'])
    expect(rowActions(LIBERATION, true)).toEqual(['get', 'add-font'])
    expect(rowActions(CALIBRI, true)).toEqual(['add-font'])
    expect(rowActions(FRAUNCES, true)).toEqual([])
  })

  it('is not there for a viewer', () => {
    expect(rowActions(LATO, false)).toEqual([])
  })

  it('says what it gets and from where, as its accessible name', () => {
    expect(getName(LATO)).toBe('Get Lato from Google Fonts')
  })

  it('says under the row which font source has the font', () => {
    expect(sourceNote(LATO)).toBe('on Google Fonts')
    expect(sourceNote(CALIBRI)).toBeNull()
  })
})

describe('Get all', () => {
  it('gets every row a font source has, saying what from where and about how much', () => {
    expect(getAll(REPORT)).toEqual({
      families: ['Lato', 'Lora', 'Liberation Serif'],
      label: 'Get all 3 from font sources',
      line: 'Lato, Lora from Google Fonts · Liberation Serif from the Liberation fonts · about 2.9 MB',
    })
  })

  it('is there only when two or more rows can be got', () => {
    expect(getAll([LATO, CALIBRI])).toBeNull()
  })

  it('gets at most 20 at a time; the others are got in the next one', () => {
    const many = Array.from({ length: 25 }, (_, n) => row(`Family ${n + 1}`, 'missing', { source: 'Google Fonts', source_size: MB }))
    const all = getAll(many)!
    expect(all.families).toHaveLength(20)
    expect(all.label).toBe('Get all 20 from font sources')
    expect(getAll(many.slice(20))!.label).toBe('Get all 5 from font sources')
  })
})

describe('a row while it is got, and after', () => {
  it('says how much of it has arrived', () => {
    expect(gettingWords(getting({ done: 0.4 * MB }), 2 * 1024 * MB)).toBe('Getting… 0.4 of 1.2 MB')
    expect(gettingWords(getting({ done: 0 }), 2 * 1024 * MB)).toBe('Getting… 0 of 1.2 MB')
  })

  it('says that it waits for another document', () => {
    expect(gettingWords(getting({ family: 'Lora', state: 'waiting' }), 0)).toBe('Waiting: Lora is being got for another document on this server')
  })

  it('says where it was got from', () => {
    expect(gettingWords(getting({ state: 'done' }), 0)).toBe('got from Google Fonts just now')
  })

  it('says in words why it could not be got, and that nothing changed', () => {
    const failed = (code: FontGetting['code']) => gettingWords(getting({ state: 'failed', code }), 2 * 1024 * MB)
    expect(failed('unreachable')).toBe('Google Fonts could not be reached from this server. Nothing changed. Try again later.')
    expect(failed('not-expected')).toBe('A file was not the one expected, so it was not used. Nothing changed. Tell an administrator.')
    expect(failed('space-full')).toBe("The server's space for fonts is full (2 GB). Ask an administrator to make room.")
    expect(failed('too-large')).toBe('Lato is too large to get from a font source. Nothing changed.')
    expect(gettingWords(getting({ state: 'left-out' }), 0)).toBe('This document has asked for 20 fonts at once. Get the others in a moment.')
  })
})

describe("Microsoft's fonts", () => {
  it('are named under the list: no font source has them, Add font… keeps one', () => {
    expect(windowsNote(REPORT)).toBe("Calibri and Segoe UI are Microsoft's fonts: no font source has them, so no Get. Add font… keeps one in this document where its maker allows it.")
    expect(windowsNote([LATO, CALIBRI])).toBe("Calibri is Microsoft's font: no font source has it, so no Get. Add font… keeps it in this document where its maker allows it.")
    expect(windowsNote([LATO])).toBeNull()
    expect(windowsNote([row('Calibri', 'as-written', { windows_family: true })])).toBeNull()
  })
})
