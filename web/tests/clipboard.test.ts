import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { isPlainTextField, readClipboardText, spliceSelection, writeClipboardText, type PlainTextField } from '~/lib/clipboard'

function field(value: string, start: number, end: number): PlainTextField & { calls: unknown[] } {
  const calls: unknown[] = []
  const f: PlainTextField & { calls: unknown[] } = {
    value,
    selectionStart: start,
    selectionEnd: end,
    calls,
    setRangeText(text, s, e, mode) {
      calls.push([text, s, e, mode])
      const from = s ?? 0
      const to = e ?? 0
      f.value = f.value.slice(0, from) + text + f.value.slice(to)
    },
  }
  return f
}

describe('isPlainTextField', () => {
  it('accepts an <input>-shaped object', () => {
    expect(isPlainTextField({ tagName: 'INPUT' })).toBe(true)
  })
  it('accepts a <textarea>-shaped object', () => {
    expect(isPlainTextField({ tagName: 'TEXTAREA' })).toBe(true)
  })
  it('rejects anything else, including null', () => {
    expect(isPlainTextField({ tagName: 'DIV' })).toBe(false)
    expect(isPlainTextField(null)).toBe(false)
  })
})

describe('spliceSelection', () => {
  it('replaces a selected range and leaves the caret after the inserted text', () => {
    const f = field('hello world', 6, 11)
    spliceSelection(f, 'there')
    expect(f.value).toBe('hello there')
    expect(f.calls).toEqual([['there', 6, 11, 'end']])
  })
  it('inserts at the end when there is no selection (both bounds null)', () => {
    const f = field('hello', null as unknown as number, null as unknown as number)
    spliceSelection(f, '!')
    expect(f.value).toBe('hello!')
  })
})

// UX-142: Edit ▸ Paste did nothing when the browser would not read the clipboard (every plain-HTTP server on a LAN),
// and "Copied" showed when copying failed. The reading and the writing say why they could not.
describe('reading the clipboard', () => {
  it('gives its text', async () => {
    expect(await readClipboardText({ readText: async () => 'hello' })).toEqual({ text: 'hello' })
  })

  it('says the browser has no clipboard to read (plain HTTP)', async () => {
    expect(await readClipboardText(undefined)).toEqual({ refused: 'unavailable' })
    expect(await readClipboardText({})).toEqual({ refused: 'unavailable' })
  })

  it('says the browser refused', async () => {
    expect(await readClipboardText({ readText: () => Promise.reject(new Error('NotAllowedError')) })).toEqual({ refused: 'refused' })
  })
})

describe('writing the clipboard', () => {
  it('is true only once the browser took the text', async () => {
    let got = ''
    expect(await writeClipboardText('x', { writeText: async (s: string) => void (got = s) })).toBe(true)
    expect(got).toBe('x')
  })

  it('is false where there is no clipboard or the browser refused', async () => {
    expect(await writeClipboardText('x', undefined)).toBe(false)
    expect(await writeClipboardText('x', { writeText: () => Promise.reject(new Error('no')) })).toBe(false)
  })
})

describe('the menu Paste of each app and the outcome table copy', () => {
  const read = (name: string) => readFileSync(new URL(`../app/components/${name}.vue`, import.meta.url), 'utf8')

  it.each(['TextWorkspace', 'Workspace', 'SlideWorkspace'])('%s: tells the person when the browser would not let it paste', (name) => {
    const source = read(name)
    expect(source).not.toContain('navigator.clipboard.readText')
    expect(source).toMatch(/pasteRefusedNotice\(/)
  })

  it('says Copied only after the browser took the table', () => {
    const source = read('OutcomePopover')
    expect(source).not.toContain('navigator.clipboard')
    expect(source).toMatch(/copied\.value = await writeClipboardText\(|if \(await writeClipboardText\(/)
  })

  it('the print preview says what went wrong in a sentence of its own, not the raw exception', () => {
    expect(read('PrintPreview')).not.toMatch(/problem\.value = \(e as Error\)\.message/)
  })
})
