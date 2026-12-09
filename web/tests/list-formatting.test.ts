// Format ▸ Bulleted List … All Numbering… in composes and creates: one set of entries for both (E11.9, M4).
import { describe, expect, it, vi } from 'vitest'
import { reactive } from 'vue'
import { listFormatting, parseListStart, type ListHost } from '~/lib/list-formatting'

const t = (msgid: string) => msgid
const heading = { id: 'h1', name: 'Heading 1', heading: 1 }

function host(over: Partial<ListHost> = {}) {
  const session = {
    makeList: vi.fn(async () => true),
    continueList: vi.fn(async () => true),
    canContinue: vi.fn(() => false),
    startAt: vi.fn(async () => true),
    indent: vi.fn(async () => true),
    numberHeadings: vi.fn(async () => true),
    newScheme: vi.fn(async () => 'mine'),
    changeScheme: vi.fn(async () => true),
    resetScheme: vi.fn(async () => true),
    removeScheme: vi.fn(async () => true),
  }
  const books = reactive({ schemes: [], lists: [{ id: 'l1', start: 4 }], styles: { h1: heading } as Record<string, unknown> })
  const h = {
    t,
    session,
    books,
    scheme: () => 'numbers' as string | null,
    item: () => ({ list: 'l1' }) as { list: string } | null,
    readonly: () => false,
    open: vi.fn(),
    close: vi.fn(),
    refocus: vi.fn(),
    ...over,
  } as unknown as ListHost & { session: typeof session; open: ReturnType<typeof vi.fn>; close: ReturnType<typeof vi.fn>; refocus: ReturnType<typeof vi.fn> }
  return h
}

describe('the first number of a list', () => {
  it('takes a whole number from 1 to 999999, nothing else', () => {
    expect(['1', '42', '999999'].map(parseListStart)).toEqual([1, 42, 999999])
    expect(['0', '-3', '1000000', 'x', ''].map(parseListStart)).toEqual([null, null, null, null, null])
  })
})

describe('the list entries of composes and creates', () => {
  it('makes a bulleted or numbered list, ticks the kind the caret is in, and gives the keyboard back', () => {
    const h = host()
    const lists = listFormatting(h)
    lists.handlers['format.bulleted-list']!.run()
    expect(h.session.makeList).toHaveBeenCalledWith('bullets')
    expect(h.refocus).toHaveBeenCalled()
    expect([lists.handlers['format.bulleted-list']!.checked!(), lists.handlers['format.numbered-list']!.checked!()]).toEqual([false, true])
  })

  it('goes on from the list before only where there is one', () => {
    const h = host()
    const lists = listFormatting(h)
    expect(lists.handlers['format.list-continue']!.notNow!()).toBe('There is no list before this one to go on from.')
    h.session.canContinue.mockReturnValue(true)
    expect(lists.handlers['format.list-continue']!.notNow!()).toBeNull()
  })

  it('indents and outdents; opens Start Numbering At… and All Numbering…', () => {
    const h = host()
    const lists = listFormatting(h)
    lists.handlers['format.list-indent']!.run()
    lists.handlers['format.list-outdent']!.run()
    lists.handlers['format.list-start']!.run()
    lists.handlers['format.all-numbering']!.run()
    expect(h.session.indent.mock.calls).toEqual([[1], [-1]])
    expect(h.open.mock.calls).toEqual([['list-start'], ['numbering']])
  })

  it('starts the list at a number it takes, closes the dialog and gives the keyboard back; ignores one it does not', () => {
    const h = host()
    const lists = listFormatting(h)
    expect(lists.listStart()).toBe('4')
    lists.startListAt('abc')
    expect(h.session.startAt).not.toHaveBeenCalled()
    lists.startListAt('7')
    expect(h.session.startAt).toHaveBeenCalledWith(7)
    expect(h.close).toHaveBeenCalled()
    expect(h.refocus).toHaveBeenCalled()
  })

  it('starts at 1 outside a list', () => {
    expect(listFormatting(host({ item: () => null })).listStart()).toBe('1')
  })

  it('numbers the headings only where a style gives a heading level', () => {
    const h = host()
    const lists = listFormatting(h)
    expect(lists.handlers['format.number-headings']!.notNow!()).toBeNull()
    lists.handlers['format.number-headings']!.run()
    expect(h.session.numberHeadings).toHaveBeenCalledWith(true)
    const none = host()
    none.books.styles = {}
    expect(listFormatting(none).handlers['format.number-headings']!.notNow!()).toBe('No style gives a heading level here.')
  })

  it('gives the numbering manager the books and the session’s requests', async () => {
    const h = host({ readonly: () => true })
    const numbering = listFormatting(h).numberingHost()
    expect(numbering.readOnly).toBe(true)
    expect(numbering.lists).toEqual([{ id: 'l1', start: 4 }])
    expect(numbering.styles).toEqual([heading])
    await numbering.newScheme('numbers', 'Mine')
    await numbering.removeScheme('mine')
    expect(h.session.newScheme).toHaveBeenCalledWith('numbers', 'Mine')
    expect(h.session.removeScheme).toHaveBeenCalledWith('mine')
  })
})
