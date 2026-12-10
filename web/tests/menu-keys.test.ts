// UX-138: the menus that are not the menu bar said role="menu" but took no arrow key, and the focus fell to the page
// when they or a popover closed.
import { readFileSync } from 'node:fs'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { DirectiveBinding, VNode } from 'vue'
import { MenuKeys, giveFocusBack, menuMove, shouldGiveFocusBack, vMenuKeys } from '../app/lib/menu-keys'

const focused: { item: Item | null } = { item: null }
class Item {
  tabIndex = 0
  constructor(
    readonly name: string,
    readonly disabled = false,
  ) {}
  focus() {
    focused.item = this as Item
  }
}

function menu(...names: string[]) {
  const items = names.map((n) => new Item(n.replace('-', ''), n.startsWith('-')))
  focused.item = null
  return { items, keys: new MenuKeys(() => items) }
}

describe('where a key takes the focus', () => {
  it('goes down and up round the ends, and Home and End to the ends', () => {
    expect(menuMove('ArrowDown', 0, 3)).toBe(1)
    expect(menuMove('ArrowDown', 2, 3)).toBe(0)
    expect(menuMove('ArrowUp', 0, 3)).toBe(2)
    expect(menuMove('Home', 2, 3)).toBe(0)
    expect(menuMove('End', 0, 3)).toBe(2)
  })

  it('is no business of the menu for any other key, or in an empty menu', () => {
    expect(menuMove('Enter', 0, 3)).toBeNull()
    expect(menuMove('a', 0, 3)).toBeNull()
    expect(menuMove('ArrowDown', -1, 0)).toBeNull()
  })
})

describe('an open menu', () => {
  it('gives the focus to its first item that can be used, the only one in the Tab order', () => {
    const { items, keys } = menu('-Cut', 'Copy', 'Paste')
    keys.open()
    expect(focused.item?.name).toBe('Copy')
    expect(items.map((i) => i.tabIndex)).toEqual([-1, 0, -1])
  })

  it('takes Down twice to the third usable item, past a greyed one, and moves the Tab stop with it', () => {
    const { items, keys } = menu('Copy', '-Cut', 'Paste', 'Delete')
    keys.open()
    expect(keys.key('ArrowDown', items[0]!)).toBe(true)
    expect(focused.item?.name).toBe('Paste')
    expect(keys.key('ArrowDown', items[2]!)).toBe(true)
    expect(focused.item?.name).toBe('Delete')
    expect(items.map((i) => i.tabIndex)).toEqual([-1, -1, -1, 0])
  })

  it('goes to the last with End and back to the first with Home', () => {
    const { items, keys } = menu('A', 'B', 'C')
    keys.open()
    keys.key('End', items[0]!)
    expect(focused.item?.name).toBe('C')
    keys.key('Home', items[2]!)
    expect(focused.item?.name).toBe('A')
  })

  it('passes by an entry greyed with aria-disabled too', () => {
    const items = ['A', 'B', 'C'].map((n) => Object.assign(new Item(n), { getAttribute: (a: string) => (a === 'aria-disabled' && n === 'B' ? 'true' : null) }))
    const keys = new MenuKeys(() => items)
    keys.open()
    keys.key('ArrowDown', items[0]!)
    expect(focused.item?.name).toBe('C')
  })

  it('leaves Enter and letters to the item', () => {
    const { items, keys } = menu('A', 'B')
    keys.open()
    expect(keys.key('Enter', items[0]!)).toBe(false)
    expect(keys.key('x', items[0]!)).toBe(false)
  })
})

describe('the focus when a menu or a popover goes', () => {
  const going = { contains: (e: unknown) => e === inside } as unknown as Element
  const inside = {} as Element
  const body = {} as Element
  const elsewhere = {} as Element

  it('goes back when it was in the menu or nowhere', () => {
    expect(shouldGiveFocusBack(inside, going, body)).toBe(true)
    expect(shouldGiveFocusBack(body, going, body)).toBe(true)
    expect(shouldGiveFocusBack(null, going, body)).toBe(true)
  })

  it('stays where an entry put it (a dialog it opened)', () => {
    expect(shouldGiveFocusBack(elsewhere, going, body)).toBe(false)
  })
})

describe('every menu of the web app that is not the menu bar', () => {
  const read = (name: string) => readFileSync(new URL(`../app/components/${name}.vue`, import.meta.url), 'utf8')
  const menus = ['ContextMenu', 'ScrapbookPanel', 'SearchPanel', 'DocumentList', 'AdminFonts']

  it.each(menus)('%s: each role="menu" has the keys', (name) => {
    const tags = [...read(name).matchAll(/<(?:ul|div)\b[^>]*role="menu"[^>]*>/g)].map((m) => m[0])
    expect(tags.length).toBeGreaterThan(0)
    for (const tag of tags) expect(tag, tag).toContain('v-menu-keys')
  })

  it('no caller looks for the first button of a menu by hand any more', () => {
    for (const name of ['SheetGrid', 'SheetObjectLayer', 'SlideCanvas']) expect(read(name)).not.toContain("[role=menu] button")
  })

  it('a popover gives the focus back to what had it before', () => {
    const popover = read('Popover')
    expect(popover).toMatch(/giveFocusBack\(/)
  })
})

describe('the directive on a menu, and giving the focus back', () => {
  // a page of fake elements: enough of the DOM for the directive, which no test here could mount
  class El {
    tabIndex = -1
    isConnected = true
    disabled = false
    focused = false
    children: El[] = []
    listeners = new Map<string, (e: unknown) => void>()
    constructor(readonly page: { active: unknown }) {}
    focus() {
      this.page.active = this
    }
    contains(other: unknown): boolean {
      return other === this || this.children.some((c) => c.contains(other))
    }
    closest() {
      return this
    }
    getAttribute() {
      return null
    }
    querySelectorAll() {
      return this.children
    }
    addEventListener(name: string, fn: (e: unknown) => void) {
      this.listeners.set(name, fn)
    }
    removeEventListener(name: string) {
      this.listeners.delete(name)
    }
  }
  const page = { active: null as unknown }
  const body = new El(page)
  const stubPage = () => {
    vi.stubGlobal('HTMLElement', El)
    vi.stubGlobal('document', {
      body,
      get activeElement() {
        return page.active
      },
    })
  }
  afterEach(() => {
    vi.unstubAllGlobals()
  })
  const hook = (name: 'mounted' | 'beforeUnmount', el: El) =>
    (vMenuKeys[name] as (el: unknown, b: DirectiveBinding, v: VNode, p: VNode | null) => void)(el, {} as DirectiveBinding, {} as VNode, null)

  it('focuses the first item on opening, walks with the arrows, and gives the focus back when the menu goes', () => {
    stubPage()
    const opener = new El(page)
    opener.focus()
    const menu = new El(page)
    const [a, b] = [new El(page), new El(page)]
    menu.children = [a, b]
    hook('mounted', menu)
    expect(page.active).toBe(a)

    let stopped = false
    const key = (k: string, mods: Record<string, boolean> = {}) =>
      menu.listeners.get('keydown')!({ key: k, target: page.active, ...mods, preventDefault() {}, stopPropagation() { stopped = true } })
    key('ArrowDown', { altKey: true })
    expect(page.active).toBe(a)
    key('Enter')
    expect(stopped).toBe(false)
    key('ArrowDown')
    expect(page.active).toBe(b)
    expect(stopped).toBe(true)

    hook('beforeUnmount', menu)
    expect(page.active).toBe(opener)
    expect(menu.listeners.size).toBe(0)
    hook('beforeUnmount', menu) // (a second time: nothing held)
  })

  it('gives no focus back to an opener that left the page, to the page itself, or where something else took it', () => {
    stubPage()
    const going = new El(page)
    const gone = Object.assign(new El(page), { isConnected: false })
    page.active = going
    giveFocusBack(gone as unknown as Element, going as unknown as Element)
    expect(page.active).toBe(going)
    giveFocusBack(body as unknown as Element, going as unknown as Element)
    giveFocusBack(null, going as unknown as Element)
    expect(page.active).toBe(going)

    const opener = new El(page)
    const dialog = new El(page)
    page.active = dialog
    giveFocusBack(opener as unknown as Element, going as unknown as Element)
    expect(page.active).toBe(dialog)
  })
})
