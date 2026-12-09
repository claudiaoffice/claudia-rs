// The panel's side of Search & replace in a workspace (E5.15): open and close it, with or without Replace, and what the
// workspace does around it.
import { describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { useSearch } from '~/lib/use-search'

function panel() {
  return { focus: vi.fn(), openReplace: vi.fn(), seed: vi.fn() }
}

describe('Search & replace in a workspace', () => {
  it('opens the panel on its field, or on Replace for a person who may write', async () => {
    let writer = false
    const search = useSearch(() => writer, vi.fn())
    const p = panel()
    search.panel.value = p
    search.openSearch(true)
    await nextTick()
    expect([search.open.value, search.replace.value]).toEqual([true, false])
    expect(p.focus).toHaveBeenCalledOnce()
    writer = true
    search.openSearch(true, 'total')
    await nextTick()
    expect(search.replace.value).toBe(true)
    expect(p.openReplace).toHaveBeenCalledOnce()
    expect(p.seed).toHaveBeenLastCalledWith('total')
  })

  it('lets the workspace make room before the panel opens', () => {
    const beforeOpen = vi.fn()
    const search = useSearch(() => true, vi.fn(), beforeOpen)
    search.openSearch()
    expect(beforeOpen).toHaveBeenCalledOnce()
    expect(search.open.value).toBe(true)
  })

  it('forgets what it found and gives the focus back when it closes', () => {
    const afterClose = vi.fn()
    const search = useSearch(() => true, afterClose)
    search.openSearch(true)
    search.view.value = { matches: [{} as never], current: 0, preview: null }
    search.closeSearch()
    expect([search.open.value, search.replace.value, search.view.value.matches]).toEqual([false, false, []])
    expect(afterClose).toHaveBeenCalledOnce()
  })
})
