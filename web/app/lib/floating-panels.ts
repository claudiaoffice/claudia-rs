// The floating panels of a document window, Search & replace and the scrapbook (D1120): both open in the same place,
// over History & Chat. With both open, the one opened (or brought forward) last lies on top, moved 24 px left and
// down, so the edge of the other shows; touching that edge, or opening it again, brings it to the front. One order
// per page: a window has one document.
import { reactive } from 'vue'

export type FloatingPanel = 'search' | 'scrapbook'

/** How far the panel on top is moved, left and down, from the one under it (D1120). */
export const STACK_SHIFT = 24

/** The panels that are open, the one at the back first. */
export function createPanelStack() {
  const order = reactive<FloatingPanel[]>([])

  /** `panel` is open now and on top (opening it again also brings it forward). */
  function front(panel: FloatingPanel) {
    const at = order.indexOf(panel)
    if (at === order.length - 1 && at >= 0) return
    if (at >= 0) order.splice(at, 1)
    order.push(panel)
  }
  function close(panel: FloatingPanel) {
    const at = order.indexOf(panel)
    if (at >= 0) order.splice(at, 1)
  }
  /** How far `panel` is moved from the common place: the one on top of another by STACK_SHIFT. */
  function shift(panel: FloatingPanel): number {
    const at = order.indexOf(panel)
    return at > 0 ? at * STACK_SHIFT : 0
  }
  /** Its stacking level: the one on top above the other. */
  function layer(panel: FloatingPanel): number {
    return 40 + Math.max(0, order.indexOf(panel))
  }
  const onTop = (panel: FloatingPanel) => order.length > 0 && order[order.length - 1] === panel
  return { order, front, close, shift, layer, onTop }
}

export type PanelStack = ReturnType<typeof createPanelStack>

/** The window's stack: one document per page, so one order. */
export const panels = createPanelStack()
