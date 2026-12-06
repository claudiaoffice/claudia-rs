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
