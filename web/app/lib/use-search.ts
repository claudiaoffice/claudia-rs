// The panel's side of Search & replace in a workspace (E5.15, D281), the same in the three apps: whether it is open,
// whether it opened with Replace showing, the panel to talk to and what the document should draw for what it found.
// How the marks are drawn (in text, on slides, on a grid) is each workspace's.
import { nextTick, ref } from 'vue'
import type { PreviewAnswer, SearchMatch } from './search'

export interface SearchView {
  matches: SearchMatch[]
  current: number | null
  preview: PreviewAnswer | null
}

interface PanelHandle {
  focus: () => void
  openReplace: () => void
  seed: (text: string) => void
}

const NOTHING: SearchView = { matches: [], current: null, preview: null }

/** `canReplace` says whether this person may write; `afterClose` gives the focus back to the document; `beforeOpen` makes
 *  room for the panel (the sheet closes a chart panel that holds no changes). */
export function useSearch(canReplace: () => boolean, afterClose: () => void, beforeOpen?: () => void) {
  const open = ref(false)
  const replace = ref(false)
  const panel = ref<PanelHandle | null>(null)
  const view = ref<SearchView>(NOTHING)

  /** Open the panel (Edit ▸ Search & Replace…, Ctrl+F; Ctrl+H with `withReplace`), starting from `seed`, the text that
   *  was selected in the document, if there is one. */
  function openSearch(withReplace = false, seed = '') {
    beforeOpen?.()
    open.value = true
    replace.value = withReplace && canReplace()
    void nextTick(() => {
      panel.value?.seed(seed)
      if (replace.value) panel.value?.openReplace()
      else panel.value?.focus()
    })
  }
  function closeSearch() {
    open.value = false
    replace.value = false
    view.value = NOTHING
    afterClose()
  }
  return { open, replace, panel, view, openSearch, closeSearch }
}
