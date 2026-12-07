<script setup lang="ts">
// UX-01: a real ARIA menu-button/menubar pattern, replacing the div soup `nav.menus` used to be (it had no roles that
// meant anything, no keyboard handling beyond a document-wide Escape, and no way to reach it without a mouse).
//
// The pattern, as agreed in `claudiaoffice-log/notes/mockups/menu-bar-states.svg` (panel D): DOM focus stays on the
// menu *button* the whole time, even while its dropdown is open — the item the person has moved to is tracked with
// `aria-activedescendant`, not by moving real focus into a floating panel. That keeps Escape trivial (focus was never
// anywhere else) and keeps one `keydown` listener on the bar doing all of the work, for the bar and for one level of
// submenu (`items`, used by "Paste as", "Row" and "Column" — D130).
import { AltAlone } from '~/lib/alt-alone'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { hintOf } from '~/lib/shortcuts'

const { t } = useI18n()

export interface MenuItem {
  /** The shell-contract action id (`file.save`, …) for an item a native shell can also drive. Omit for an item that
   * only exists on the web (a wrap mode, Show As of a reference). The menus are assembled from the definition
   * (`lib/menus/assemble.ts`), which gives every entry its id. */
  id?: string
  label: string
  hint?: string
  /** `target` is `'on'`/`'off'` when the shell asked for a checkable item by name; a click never passes one. */
  action?: (target?: 'on' | 'off') => void
  disabled?: boolean
  /** Of a greyed entry: the workspace's sentence that says why it cannot be chosen now (`Handler.notNow`). */
  why?: string
  separator?: boolean
  /** A choice that is on or off: shown with a tick. */
  checked?: boolean
  /** One level of flyout: a submenu of the definition (Paste As ▸ Plain Text), or the choices of an entry (Wrap Text… ▸
   * its modes). Items of a submenu may carry `id` too, but may not nest a submenu of their own. */
  items?: MenuItem[]
}
export interface Menu {
  label: string
  items: MenuItem[]
  /** What to say the first time the menu opens: entries were left out of it because the person may only look (UX-69). */
  told?: () => void
}

const props = defineProps<{ menus: Menu[] }>()

const root = ref<HTMLElement | null>(null)
const titleRefs = ref<HTMLButtonElement[]>([])
const openIndex = ref<number | null>(null)
/** Index into the open menu's clickable items (separators excluded), or the open submenu's, while one is open. */
const activeItem = ref<number | null>(null)
const activeSub = ref<number | null>(null)
/** Which title has the roving tabindex, independent of whether a menu is open. */
const focused = ref(0)
let typeahead = ''
let typeaheadTimer: ReturnType<typeof setTimeout> | undefined

/** The menu as it was when it opened (D1603): what fits may change while it is open (a colleague's step, the ai), and an
 * entry must not move under the pointer. Whether the chosen entry still fits is judged when it runs. */
const frozen = ref<Menu | null>(null)
const openMenu = computed(() => (openIndex.value === null ? null : frozen.value))
const clickable = computed(() => (openMenu.value?.items ?? []).filter((it) => !it.separator))
const activeTop = computed<MenuItem | null>(() => (activeItem.value === null ? null : (clickable.value[activeItem.value] ?? null)))
const subItems = computed(() => (activeTop.value?.items ?? []).filter((it) => !it.separator))
const activeSubItem = computed<MenuItem | null>(() => (activeSub.value === null ? null : (subItems.value[activeSub.value] ?? null)))

/** The key beside an entry: the one table's (`menus.generated.ts`, the same in every client, UX-35) for an entry with an
 * id, else what the entry says itself (the List flyout's Tab, an id-less entry). */
function hintFor(item: MenuItem): string | undefined {
  return hintOf(item.id) ?? item.hint
}

function idOf(menuIndex: number, item: MenuItem | null | undefined): string | undefined {
  return item ? `menuitem-${menuIndex}-${item.label}` : undefined
}
/** What `aria-activedescendant` should be right now (the submenu item wins once one is open). */
const activeDescendant = computed(() => {
  if (openIndex.value === null) return undefined
  if (activeSub.value !== null) return idOf(openIndex.value, activeSubItem.value)
  return idOf(openIndex.value, activeTop.value)
})

function titleId(i: number) {
  return `menu-title-${i}`
}

function choose(item: MenuItem) {
  if (item.separator) return
  if (item.disabled) {
    if (item.id) {
      // a greyed entry of the menus, clicked anyway: it says why it cannot be chosen now, and runs nothing (UX-69)
      close()
      item.action?.()
    }
    return
  }
  if (item.items) {
    // A click on a flyout parent (Manage, Paste as, Row, Column) opens its own submenu — the same thing hovering it
    // does below — rather than doing nothing, which the owner's 2026-11-06 report read as the submenu being gone.
    // It only ever opens: a mouse reaches the item by hovering, which has already opened the flyout, so a click that
    // toggled would close it again under the pointer (found by e2e/demo.cjs, File ▸ Manage ▸ Share…).
    activeItem.value = clickable.value.indexOf(item)
    activeSub.value = 0
    return
  }
  close()
  item.action?.()
}

/** Hovering a top-level item: makes it active, and opens its flyout at once if it has one — a flyout that only
 * opened for keyboard users (Arrow-Right) read as missing to anyone using the mouse (the owner's 2026-11-06
 * report, Edit ▸ Row / Edit ▸ Column in computes). */
function enterItem(item: MenuItem) {
  if (item.disabled) return
  activeItem.value = clickable.value.indexOf(item)
  activeSub.value = item.items ? 0 : null
}

/** The menus that said, once, why entries were left out of them. */
const toldOnce = new Set<string>()
function open(i: number, { focusFirst = false }: { focusFirst?: boolean } = {}) {
  const menu = props.menus[i]
  if (menu?.told && !toldOnce.has(menu.label)) {
    toldOnce.add(menu.label)
    menu.told()
  }
  if (openIndex.value !== i) frozen.value = props.menus[i] ?? null
  openIndex.value = i
  focused.value = i
  activeSub.value = null
  activeItem.value = focusFirst ? firstEnabled(0, 1) : null
  titleRefs.value[i]?.focus()
}

function close() {
  openIndex.value = null
  frozen.value = null
  activeItem.value = null
  activeSub.value = null
}

function toggle(i: number) {
  if (openIndex.value === i) close()
  else open(i)
}

// ------------------------------------------------------------------------------------------------------- moving
function clamp(n: number, len: number): number {
  return len === 0 ? 0 : ((n % len) + len) % len
}
function firstEnabled(from: number, step: 1 | -1): number | null {
  const items = clickable.value
  if (!items.length) return null
  let i = from
  for (let tries = 0; tries < items.length; tries++, i = clamp(i + step, items.length)) {
    if (!items[i]!.disabled) return i
  }
  return null
}
function moveItem(step: 1 | -1) {
  if (!clickable.value.length) return
  const from = activeItem.value === null ? (step === 1 ? -1 : 0) : clamp(activeItem.value + step, clickable.value.length)
  activeItem.value = firstEnabled(from, step)
  activeSub.value = null
}
function moveSub(step: 1 | -1) {
  if (!subItems.value.length) return
  const from = activeSub.value === null ? (step === 1 ? 0 : subItems.value.length - 1) : clamp(activeSub.value + step, subItems.value.length)
  activeSub.value = from
}
function moveTitle(step: 1 | -1) {
  jumpTitle(clamp(focused.value + step, props.menus.length))
}
function jumpTitle(next: number) {
  if (openIndex.value !== null) open(next) // "switch menu, opening the neighbour" — panel D
  else {
    focused.value = next
    titleRefs.value[next]?.focus()
  }
}

function activate() {
  if (activeSub.value !== null) {
    const item = activeSubItem.value
    if (item && !item.disabled) {
      close()
      item.action?.()
    }
    return
  }
  const item = activeTop.value
  if (!item || item.disabled) return
  if (item.items) {
    activeSub.value = 0
    return
  }
  close()
  item.action?.()
}

/** Cyclic search starting just after whichever item is active now, wrapping around (a letter key "types ahead"). */
function onTypeahead(letter: string) {
  clearTimeout(typeaheadTimer)
  typeahead += letter.toLowerCase()
  typeaheadTimer = setTimeout(() => (typeahead = ''), 600)
  const inSub = activeSub.value !== null
  const items = inSub ? subItems.value : clickable.value
  const current = inSub ? activeSub.value : activeItem.value
  if (!items.length) return
  for (let step = 1; step <= items.length; step++) {
    const i = clamp((current ?? -1) + step, items.length)
    if (!items[i]!.disabled && items[i]!.label.toLowerCase().startsWith(typeahead)) {
      if (inSub) activeSub.value = i
      else activeItem.value = i
      return
    }
  }
}

// ------------------------------------------------------------------------------------------------------- keyboard
function onKeydown(event: KeyboardEvent) {
  const inSub = activeSub.value !== null
  switch (event.key) {
    case 'ArrowDown':
      event.preventDefault()
      if (openIndex.value === null) open(focused.value, { focusFirst: true })
      else if (inSub) moveSub(1)
      else moveItem(1)
      return
    case 'ArrowUp':
      event.preventDefault()
      if (openIndex.value === null) open(focused.value, { focusFirst: true })
      else if (inSub) moveSub(-1)
      else moveItem(-1)
      return
    case 'ArrowRight':
      event.preventDefault()
      if (openIndex.value === null) moveTitle(1)
      else if (!inSub && activeTop.value?.items) activeSub.value = 0
      else if (!inSub) moveTitle(1)
      return
    case 'ArrowLeft':
      event.preventDefault()
      if (openIndex.value === null) moveTitle(-1)
      else if (inSub) activeSub.value = null
      else moveTitle(-1)
      return
    case 'Home':
      event.preventDefault()
      if (openIndex.value === null) jumpTitle(0)
      else if (inSub) activeSub.value = 0
      else activeItem.value = firstEnabled(0, 1)
      return
    case 'End':
      event.preventDefault()
      if (openIndex.value === null) jumpTitle(props.menus.length - 1)
      else if (inSub) activeSub.value = subItems.value.length - 1
      else activeItem.value = firstEnabled(clickable.value.length - 1, -1)
      return
    case 'Enter':
    case ' ':
      event.preventDefault()
      if (openIndex.value === null) open(focused.value, { focusFirst: true })
      else activate()
      return
    case 'Escape':
      if (inSub) activeSub.value = null
      else close()
      return
    default:
      if (event.key.length === 1 && openIndex.value !== null && !event.ctrlKey && !event.metaKey && !event.altKey) onTypeahead(event.key)
  }
}

// Alt or F10 anywhere on the page moves focus to the bar without opening it (panel D: "Reach the bar"). Alt held
// through a drag (no snapping) is not a lone Alt (UX-139).
const altAlone = new AltAlone()
const notAlone = () => altAlone.other()
const draggedWithAlt = (event: PointerEvent) => {
  if (event.buttons) altAlone.other()
}
function onWindowKeydown(event: KeyboardEvent) {
  if (event.key === 'F10' && !event.ctrlKey && !event.shiftKey && !event.metaKey) {
    event.preventDefault()
    titleRefs.value[focused.value]?.focus()
    return
  }
  altAlone.keydown(event)
}
function onWindowKeyup(event: KeyboardEvent) {
  if (altAlone.keyup(event)) titleRefs.value[focused.value]?.focus()
}

function outside(event: MouseEvent) {
  if (root.value && !root.value.contains(event.target as Node)) close()
}
onMounted(() => {
  window.addEventListener('mousedown', outside)
  window.addEventListener('keydown', onWindowKeydown)
  window.addEventListener('keyup', onWindowKeyup)
  window.addEventListener('pointerdown', notAlone, { capture: true })
  window.addEventListener('pointermove', draggedWithAlt, { capture: true })
  window.addEventListener('wheel', notAlone, { capture: true, passive: true })
})
onBeforeUnmount(() => {
  window.removeEventListener('mousedown', outside)
  window.removeEventListener('keydown', onWindowKeydown)
  window.removeEventListener('keyup', onWindowKeyup)
  window.removeEventListener('pointerdown', notAlone, { capture: true })
  window.removeEventListener('pointermove', draggedWithAlt, { capture: true })
  window.removeEventListener('wheel', notAlone, { capture: true })
  clearTimeout(typeaheadTimer)
})
</script>

<template>
  <nav ref="root" class="menus" :aria-label="t('menu')" @keydown="onKeydown">
    <div role="menubar" class="bar">
      <div v-for="(menu, i) in menus" :key="menu.label" class="menu">
        <button
          :id="titleId(i)"
          :ref="(el) => (titleRefs[i] = el as HTMLButtonElement)"
          type="button"
          class="title"
          role="menuitem"
          :class="{ open: openIndex === i }"
          :tabindex="focused === i ? 0 : -1"
          aria-haspopup="menu"
          :aria-expanded="openIndex === i"
          :aria-controls="openIndex === i ? `menu-drop-${i}` : undefined"
          :aria-activedescendant="openIndex === i ? activeDescendant : undefined"
          @click="toggle(i)"
          @mouseenter="openIndex !== null && open(i)"
          @focus="focused = i"
        >
          {{ menu.label }}
        </button>
        <ul v-if="openIndex === i" :id="`menu-drop-${i}`" class="drop" role="menu" :aria-labelledby="titleId(i)">
          <template v-for="(item, j) in openMenu?.items ?? []" :key="j">
            <li v-if="item.separator" class="sep" role="separator" />
            <li v-else class="item-wrap">
              <button
                :id="idOf(i, item)"
                type="button"
                :role="item.checked !== undefined ? 'menuitemcheckbox' : 'menuitem'"
                :aria-checked="item.checked"
                :aria-haspopup="item.items ? 'menu' : undefined"
                :aria-expanded="item.items ? activeTop === item : undefined"
                :aria-disabled="item.disabled || undefined"
                :class="{ active: activeTop === item }"
                tabindex="-1"
                @click="choose(item)"
                @mouseenter="enterItem(item)"
              >
                <span><i v-if="item.checked !== undefined" class="tick" aria-hidden="true">{{ item.checked ? '✓' : '' }}</i><span class="label">{{ item.label }}</span></span>
                <kbd v-if="hintFor(item)">{{ hintFor(item) }}</kbd>
                <span v-if="item.items" class="arrow" aria-hidden="true">▸</span>
              </button>
              <ul v-if="item.items && activeTop === item && activeSub !== null" class="drop sub" role="menu" :aria-label="item.label">
                <template v-for="(sub, k) in item.items" :key="k">
                  <li v-if="sub.separator" class="sep" role="separator" />
                  <li v-else>
                    <button
                      :id="idOf(i, sub)"
                      type="button"
                      :role="sub.checked !== undefined ? 'menuitemcheckbox' : 'menuitem'"
                      :aria-checked="sub.checked"
                      :aria-disabled="sub.disabled || undefined"
                      :class="{ active: activeSubItem === sub }"
                      tabindex="-1"
                      @click="choose(sub)"
                      @mouseenter="!sub.disabled && (activeSub = subItems.indexOf(sub))"
                    >
                      <span><i v-if="sub.checked !== undefined" class="tick" aria-hidden="true">{{ sub.checked ? '✓' : '' }}</i><span class="label">{{ sub.label }}</span></span>
                      <kbd v-if="hintFor(sub)">{{ hintFor(sub) }}</kbd>
                    </button>
                  </li>
                </template>
              </ul>
            </li>
          </template>
        </ul>
      </div>
    </div>
  </nav>
</template>

<style scoped>
.tick {
  display: inline-block;
  width: 1.3em;
  font-style: normal;
  color: var(--app-text); /* --app as literal text fails contrast in dark mode — the owner's 2026-11-06 report */
}
.menus {
  background: var(--surface);
  border-bottom: 1px solid var(--line);
  height: 32px;
}
/* A native shell draws its own menus (`shell.nativeMenu`, the workspace components below), so the page's own copy
 * is not shown -- but it stays in the DOM with its row still reserved (`height: 0` collapses it without a layout
 * jump) rather than being removed, the same way the old `shim.js` it replaces (D121) hid it: with
 * `visibility: hidden`, which also drops it from the accessibility tree, same as removing it would. */
.menus.hidden {
  visibility: hidden;
  height: 0;
  min-height: 0;
  padding: 0;
  border: 0;
  overflow: visible;
}
.bar {
  display: flex;
  gap: 2px;
  padding: 2px 10px;
  height: 100%;
}
.menu {
  position: relative;
}
.title {
  border: 0;
  background: transparent;
  padding: 4px 10px;
  border-radius: 6px;
  height: 28px;
}
.title:hover,
.title.open {
  background: var(--mist);
  /* `--mist` stays light in dark mode by design (same as `SheetGrid.vue`'s `.colhead.on`) — pin the text to Ink
   * rather than following `--text` into Paper, or a highlighted item goes unreadable in dark mode. */
  color: var(--ink);
}
.title:focus-visible {
  outline: 2px solid var(--app-dark);
  outline-offset: -2px;
}
.drop {
  position: absolute;
  top: 30px;
  left: 0;
  z-index: 40;
  min-width: 250px;
  list-style: none;
  margin: 0;
  padding: 6px;
  background: var(--surface);
  border: 1px solid var(--line-field); /* a floating panel's own edge, not a divider — same fix as Modal.vue */
  border-radius: var(--radius-floating);
  box-shadow: var(--shadow);
}
.item-wrap {
  position: relative;
}
.drop button {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 24px;
  border: 0;
  background: transparent;
  text-align: left;
  padding: 6px 10px;
  border-radius: 6px;
}
.drop button:hover:not([aria-disabled='true']),
.drop button.active:not([aria-disabled='true']) {
  background: var(--mist);
  color: var(--ink); /* same dark-mode fix as .title above */
}
.drop button[aria-disabled='true'] {
  color: var(--muted);
  cursor: default;
}
.arrow {
  color: var(--muted);
  font-size: 11px;
}
.drop.sub {
  top: -6px;
  left: 100%;
  margin-left: 6px;
}
kbd {
  font: 400 12px var(--font-mono);
  color: var(--muted);
}
.sep {
  height: 1px;
  background: var(--line);
  margin: 5px 4px;
}
</style>
