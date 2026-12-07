// The keys of every menu that is not the menu bar (UX-138): a context menu, the "More" menus of the scrapbook and of
// the search, the collections of a document in the open dialog, a font collection's menu. Each said `role="menu"` and
// took no arrow key; after Esc the focus fell to the top of the page (WCAG 2.1.1, 2.4.3).
//
// `v-menu-keys` on the element with `role="menu"`: the first item that can be used takes the focus when the menu opens;
// Down and Up go to the next and the previous one (round), Home and End to the first and the last; only the item that
// has the focus is in the Tab order (a roving tabindex); when the menu goes while the focus is in it, the focus goes
// back to what had it before (the button that opened it, the cell, the object). The menu bar has its own keys
// (`MenuBar.vue`).
import type { ObjectDirective } from 'vue'

/** An item as the keys see it: a button of the menu. */
export interface MenuItemLike {
  disabled?: boolean
  /** A greyed entry of the menus is `aria-disabled` (a click on it says why, UX-69): the keys pass it by too. */
  getAttribute?(name: string): string | null
  tabIndex: number
  focus: (options?: FocusOptions) => void
}

/** Where a key takes the focus in a list of `count` items, from `current` (-1: none); null for a key that is not ours. */
export function menuMove(key: string, current: number, count: number): number | null {
  if (count === 0) return null
  switch (key) {
    case 'ArrowDown':
      return current < 0 ? 0 : (current + 1) % count
    case 'ArrowUp':
      return current < 0 ? count - 1 : (current - 1 + count) % count
    case 'Home':
      return 0
    case 'End':
      return count - 1
    default:
      return null
  }
}

/** The keys of one open menu, over the items it has now (a submenu opened in place adds its own). */
export class MenuKeys<T extends MenuItemLike> {
  constructor(private readonly items: () => T[]) {}

  private usable(): T[] {
    return this.items().filter((item) => !item.disabled && item.getAttribute?.('aria-disabled') !== 'true')
  }

  /** The menu opened: its first usable item takes the focus and is the one in the Tab order. */
  open(): void {
    const usable = this.usable()
    this.rove(usable, usable[0])
    usable[0]?.focus({ preventScroll: true })
  }

  /** A key on `on`, an item of the menu: true when the menu took it (the caller stops it there). */
  key(key: string, on: T): boolean {
    const usable = this.usable()
    const next = menuMove(key, usable.indexOf(on), usable.length)
    if (next === null) return false
    this.rove(usable, usable[next])
    usable[next]?.focus({ preventScroll: true })
    return true
  }

  private rove(usable: T[], current: T | undefined): void {
    for (const item of this.items()) item.tabIndex = item === current || (!current && usable[0] === item) ? 0 : -1
  }
}

/** Whether the focus should go back to what had it before something went: the focus was in the thing that goes, or is
 * nowhere (the page itself). Focus that something else took meanwhile (a dialog an entry opened) stays where it is. */
export function shouldGiveFocusBack(active: Element | null, going: Element, body: Element | null): boolean {
  return active === null || active === body || going.contains(active)
}

/** Give the focus back to `opener` if it is still on the page and can take it. */
export function giveFocusBack(opener: Element | null, going: Element): void {
  if (typeof document === 'undefined') return
  if (!(opener instanceof HTMLElement) || !opener.isConnected || opener === document.body) return
  if (shouldGiveFocusBack(document.activeElement, going, document.body)) opener.focus({ preventScroll: true })
}

const ITEMS = '[role="menuitem"], [role="menuitemcheckbox"], [role="menuitemradio"]'
type Held = { keys: MenuKeys<HTMLElement & { disabled?: boolean }>; opener: Element | null; onKey: (event: KeyboardEvent) => void }
const held = new WeakMap<HTMLElement, Held>()

export const vMenuKeys: ObjectDirective<HTMLElement> = {
  mounted(el) {
    const keys = new MenuKeys(() => Array.from(el.querySelectorAll<HTMLElement & { disabled?: boolean }>(ITEMS)))
    const onKey = (event: KeyboardEvent) => {
      const on = (event.target as Element | null)?.closest<HTMLElement>(ITEMS)
      if (!on || !el.contains(on) || event.altKey || event.ctrlKey || event.metaKey) return
      if (keys.key(event.key, on)) {
        event.preventDefault()
        event.stopPropagation() // (the grid, the slide or the text below would move too)
      }
    }
    held.set(el, { keys, opener: document.activeElement, onKey })
    el.addEventListener('keydown', onKey)
    keys.open()
  },
  beforeUnmount(el) {
    const mine = held.get(el)
    if (!mine) return
    el.removeEventListener('keydown', mine.onKey)
    giveFocusBack(mine.opener, el)
    held.delete(el)
  },
}
