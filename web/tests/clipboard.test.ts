import { readFileSync } from 'node:fs'
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  copySelection,
  cutSelection,
  isPlainTextField,
  pasteAsPlainText,
  pasteRefusedNotice,
  readClipboardText,
  spliceSelection,
  writeClipboardText,
  type PlainTextField,
} from '~/lib/clipboard'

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

  it.each(['TextWorkspace', 'SheetWorkspace', 'SlideWorkspace'])('%s: tells the person when the browser would not let it paste', (name) => {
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

describe('Copy, Cut and Paste as plain text from a menu', () => {
  const doc = (result: boolean | Error) =>
    ({
      execCommand: (..._: unknown[]) => {
        if (result instanceof Error) throw result
        return result
      },
    }) as unknown as Document

  it('copies and cuts through the browser, and says false where it refuses', () => {
    expect(copySelection(doc(true))).toBe(true)
    expect(cutSelection(doc(true))).toBe(true)
    expect(copySelection(doc(new Error('no')))).toBe(false)
    expect(cutSelection(doc(new Error('no')))).toBe(false)
  })

  class FakeElement {
    isContentEditable = true
  }
  const withClipboard = (readText?: () => Promise<string>) => {
    vi.stubGlobal('navigator', readText ? { clipboard: { readText } } : {})
    vi.stubGlobal('HTMLElement', FakeElement)
  }
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('is refused where the browser has no clipboard for the page', async () => {
    withClipboard()
    expect(await pasteAsPlainText(null, doc(true))).toBe('refused')
  })

  it('does nothing when the clipboard holds no text', async () => {
    withClipboard(async () => '')
    expect(await pasteAsPlainText(null, doc(true))).toBe('empty')
  })

  it('splices the text into a field', async () => {
    withClipboard(async () => 'B')
    const input = Object.assign(field('AC', 1, 1), { tagName: 'INPUT' })
    expect(await pasteAsPlainText(input as unknown as Element, doc(true))).toBe('pasted')
    expect(input.value).toBe('ABC')
  })

  it('inserts the text into editable words, or says nowhere when the browser does not', async () => {
    withClipboard(async () => 'B')
    const words = new FakeElement() as unknown as Element
    expect(await pasteAsPlainText(words, doc(true))).toBe('pasted')
    expect(await pasteAsPlainText(words, doc(false))).toBe('nowhere')
    expect(await pasteAsPlainText(words, doc(new Error('no')))).toBe('nowhere')
    expect(await pasteAsPlainText({} as Element, doc(true))).toBe('nowhere')
  })

  it('tells the person which key pastes', () => {
    const said: string[] = []
    pasteRefusedNotice((text) => said.push(text))
    expect(said[0]).toMatch(/^Your browser lets only .+ paste here\.$/)
  })
})
