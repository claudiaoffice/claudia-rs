// Charts in the sheet workspace (E6.6): Insert ▸ Chart… opens a panel beside the sheet (D1865), another panel closes it
// unless the person changed something; a chart goes onto a slide of its own and back onto a sheet (E6.31, D1475, D1869).
import { computed, ref } from 'vue'
import { bounds } from './selection'
import type { ChartShownAs } from './session'
import type { SheetContext } from './sheet-context'

const CHART_HEIGHT = 300 // pixels; a chart has no aspect of its own to keep, so this default is just a size
const CHART_WIDTH = 480

/** What the chart panel lets the workspace do. */
export interface ChartPanelApi {
  isChanged(): boolean
  focus(): void
  stay(): void
}

export interface ChartHost extends SheetContext {
  /** The panel, while it is open. */
  panel: () => ChartPanelApi | null | undefined
  /** The keyboard back to what is shown: the grid, or the slide. */
  refocus: () => void
  /** Give the slide shown the keyboard. */
  focusSlide: () => void
  showTab: (id: string, kind: 'sheet' | 'slide') => Promise<void>
  /** Wait until what was shown is drawn. */
  drawn: () => Promise<void>
}

export function useSheetCharts(c: ChartHost) {
  const { session } = c
  const state = session.state
  const b = computed(() => bounds(c.sel.value))
  const open = ref(false)
  /** The chart the panel changes (D1876), `null` for a new one. There is one panel: it stays with what somebody changed. */
  const changed = ref<{ object: string; chart: string } | null>(null)

  /** Where a new chart goes: at the selection's top-left cell, the same corner as the data it charts. */
  const anchor = () => ({ row: b.value.r0, col: b.value.c0, w: CHART_WIDTH, h: CHART_HEIGHT })

  function show(change: { object: string; chart: string } | null) {
    if (open.value && changed.value?.object === change?.object) return c.panel()?.focus()
    if (open.value && c.panel()?.isChanged()) return c.panel()?.stay()
    changed.value = change
    open.value = true
  }
  /** Insert ▸ Chart…: the panel, for a new chart. */
  const openNew = () => show(null)
  /** "Chart…" of a chart: the panel, filled in. */
  function change(object: string) {
    const chart = state.objects[object]?.ref
    if (chart) show({ object, chart })
  }
  function close() {
    open.value = false
    c.refocus()
  }

  /** A chart was made: a new slide is shown with nothing selected on it, a chart on the slide shown or on the sheet is
   * selected. */
  async function inserted(made: { object: string; slide: string | null }, showAs: ChartShownAs) {
    open.value = false
    if (showAs === 'slide' && made.slide) return c.showTab(made.slide, 'slide')
    if (showAs === 'on_slide') {
      await session.select(made.object)
      return c.focusSlide()
    }
    c.grid()?.selectObject(made.object)
    c.grid()?.focus()
  }

  /** The object menu's "Move to Slide": the chart goes onto a new slide, which is shown. */
  async function moveToSlide(object: string) {
    const slide = await session.moveToSlide(object)
    if (slide) await c.showTab(slide, 'slide')
  }

  /** The object menu's "Move to Sheet" (UX-119): the sheet is shown with the chart selected and in view. */
  async function moveToSheet(object: string) {
    const sheet = await session.moveToSheet(object)
    if (!sheet) return
    await session.select(null) // (it is let go of as an object of the slide, which may be gone already)
    await c.showTab(sheet, 'sheet')
    await c.drawn() // (the grid takes the place of the slide)
    c.grid()?.showObject(object)
    c.grid()?.focus()
  }

  return { open, changed, anchor, openNew, change, close, inserted, moveToSlide, moveToSheet }
}
