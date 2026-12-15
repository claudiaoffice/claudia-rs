import { describe, expect, it } from 'vitest'
import { firstWords, inbox, inFolder, media, search, type ScrapbookNote, type ScrapbookView } from '~/lib/scrapbook'

const note = (id: string, text: string, made: string, o: Partial<ScrapbookNote> = {}): ScrapbookNote => ({
  id, kind: 'text', text, made, image: null, folder: null, pins: [], shared: null, ...o,
})
const book: ScrapbookView = {
  folders: [{ id: 'f1', name: 'Interviews' }],
  notes: [
    note('n1', 'Ask Mara about the figures', '2026-12-06T09:00:00.000Z'),
    note('n2', 'Janitor, school 7', '2026-12-06T10:00:00.000Z', { folder: 'f1' }),
    note('n3', 'Boiler room', '2026-12-06T11:00:00.000Z', { kind: 'image', image: 'abc' }),
    note('n4', '', '2026-12-06T12:00:00.000Z', { kind: 'image', image: 'def', folder: 'f1' }),
  ],
}

describe('what the scrapbook panel shows (E16.7, D2101)', () => {
  it('has in the Inbox every note in no folder, newest first', () => {
    expect(inbox(book).map((n) => n.id)).toEqual(['n3', 'n1'])
  })
  it('has in Media every picture note, wherever it is filed', () => {
    expect(media(book).map((n) => n.id)).toEqual(['n4', 'n3'])
  })
  it('has in a folder of hers what she filed there', () => {
    expect(inFolder(book, 'f1').map((n) => n.id)).toEqual(['n4', 'n2'])
  })
  it('finds the notes with all the words, in any case and order', () => {
    expect(search(book, 'mara ASK').map((n) => n.id)).toEqual(['n1'])
    expect(search(book, '  ').length).toBe(4)
    expect(search(book, 'nothing like this')).toEqual([])
  })
  it('shows a row as the first line, cut at a word', () => {
    expect(firstWords('One line\nand the next')).toBe('One line')
    expect(firstWords('Need degree-day data for the pilot winter before we say anything', 30)).toBe('Need degree-day data for the…')
    expect(firstWords('   ')).toBe('')
  })
})

describe('a picture of the scrapbook', () => {
  it('is shown with the type its bytes say', async () => {
    const { pictureUrl } = await import('~/lib/scrapbook')
    expect(pictureUrl('iVBORw0K')).toBe('data:image/png;base64,iVBORw0K')
    expect(pictureUrl('/9j/4AAQ')).toMatch(/^data:image\/jpeg;/)
    expect(pictureUrl('R0lGODlh')).toMatch(/^data:image\/gif;/)
    expect(pictureUrl('PHN2ZyB4')).toMatch(/^data:image\/svg\+xml;/)
  })
})

describe('pinning a note in a text (D1108)', () => {
  it('keeps the words selected in the first paragraph, at most 300 characters, and none for a caret', async () => {
    const { quoteOf, MAX_QUOTE } = await import('~/lib/scrapbook-composes')
    expect(quoteOf('Heating demand fell by 11 % in the first winter.', 15, 27)).toBe('fell by 11 %')
    expect(quoteOf('abc', 1, 1)).toBeNull()
    expect(quoteOf('x'.repeat(400), 0, 400)?.length).toBe(MAX_QUOTE)
  })

  it('counts, per paragraph, the notes pinned in it that are still there', async () => {
    const { pinnedIn } = await import('~/lib/scrapbook-store')
    const pinned: ScrapbookView = {
      folders: [],
      notes: [
        note('a', 'one', '2026-12-06T09:00:00.000Z', { pins: [{ element: 'p1', quote: 'x' }, { element: 'p1', quote: 'y' }] }),
        note('b', 'two', '2026-12-06T09:00:00.000Z', { pins: [{ element: 'p1', quote: null }, { element: 'p2', quote: 'gone' }] }),
      ],
    }
    const counts = pinnedIn(pinned, (pin) => pin.quote !== 'gone')
    expect([...counts]).toEqual([['p1', 2]])
  })
})

describe('pinning a note in a workbook (D1108)', () => {
  it('writes a range as its sheet and A1 form, and reads it back', async () => {
    const { rangeElement, rangeOf } = await import('~/lib/scrapbook-sheets')
    expect(rangeElement({ sheet: 's1', r0: 1, c0: 3, r1: 8, c1: 3 })).toBe('s1!D2:D9')
    expect(rangeElement({ sheet: 's1', r0: 2, c0: 1, r1: 2, c1: 1 })).toBe('s1!B3')
    expect(rangeOf('s1!D2:D9')).toEqual({ sheet: 's1', r0: 1, c0: 3, r1: 8, c1: 3 })
    expect(rangeOf('sheet!with!marks!AA10')).toEqual({ sheet: 'sheet!with!marks', r0: 9, c0: 26, r1: 9, c1: 26 })
  })

  it('reads anything else as no range: a slide is pinned by its id', async () => {
    const { rangeOf } = await import('~/lib/scrapbook-sheets')
    expect(rangeOf('slide-3')).toBeNull()
    expect(rangeOf('s1!not a range')).toBeNull()
  })
})
