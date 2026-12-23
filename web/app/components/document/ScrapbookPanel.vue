<script setup lang="ts">
// View ▸ Scrapbook (E16.7, D1117): a person's private notes in this document, in a floating panel over History & Chat
// that she can move (D1120). Texts and pictures, in the automatic Inbox and Media and her own folders, each note opening
// into a card; pinned to places in the text, shared into it as a copy (D2124). Only she sees any of it: every request
// is answered to her window alone (D2122), and none of it is in the history or the chat. What needs the document (the
// words selected, going to a place, sharing) is the app's `host`; without one those buttons say they are not here yet.
import { vMenuKeys } from '~/lib/menu-keys'
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { DocumentWindowSession } from '~/lib/window-session'
import { downloadBase64 } from '~/lib/download'
import { panels } from '~/lib/floating-panels'
import { useI18n } from '~/lib/i18n'
import { fileToBase64 } from '~/lib/images'
import {
  inbox,
  inFolder,
  NOTE_TYPE,
  media,
  pictureUrl,
  search,
  type ScrapbookChange,
  type ScrapbookHost,
  type ScrapbookNote,
  type ScrapbookPin,
} from '~/lib/scrapbook'
import { scrapbookOf } from '~/lib/scrapbook-store'
import { useDraggable } from '~/lib/use-draggable'
import Popover from '~/components/ui/Popover.vue'

const props = defineProps<{ session: DocumentWindowSession; host: ScrapbookHost | null }>()
const emit = defineEmits<{ close: [] }>()

// `t` stays this bare: `scripts/extract_i18n.py` only recognises an unqualified `t('…')` call.
const { t } = useI18n()

// the person's scrapbook while the document is open, the same the flags in the margin show (`lib/scrapbook-store.ts`)
const store = scrapbookOf(props.session)
const book = computed(() => store.state.book)
const selected = ref<string | null>(null)
const query = ref('')
const jotText = ref('')
const draft = ref('')
// what she opened or closed; until then a folder is open, but Media, which repeats the pictures, is not
const open = ref<Record<string, boolean>>({})
const isOpen = (id: string) => open.value[id] ?? id !== 'media'
const pictures = ref<Record<string, string>>({})
const said = ref('')
const removed = ref<{ note: ScrapbookNote; picture: string | null } | null>(null)
const menu = ref<{ x: number; y: number } | null>(null)
const menuButton = ref<HTMLElement | null>(null)
const folderMenu = ref<{ id: string; x: number; y: number } | null>(null)
const naming = ref<{ id: string | null; name: string } | null>(null)
const dropping = ref(false)
/** The folder a note is dragged over, to show where it would go. */
const over = ref<string | null>(null)
const root = ref<HTMLElement | null>(null)
const jotField = ref<HTMLTextAreaElement | null>(null)
const filePick = ref<HTMLInputElement | null>(null)
let undoTimer: ReturnType<typeof setTimeout> | undefined

// moved by its header or with Alt + the arrows, and opened again where it was put, in this window (D2101)
const { offset, moving, start: startMove, key: moveKey, refit } = useDraggable(root, 'scrapbook-panel')

const searching = computed(() => query.value.trim() !== '')
/** The notes pinned to the element whose flag was clicked, newest first; `null` when no flag asked. */
const pinnedHere = computed(() => {
  const element = store.state.pinnedTo
  if (element === null) return null
  return book.value.notes.filter((n) => n.pins.some((p) => p.element === element)).sort((a, b) => (a.made < b.made ? 1 : -1))
})
const found = computed(() => search(book.value, query.value))
const note = computed(() => book.value.notes.find((n) => n.id === selected.value) ?? null)
const groups = computed(() => [
  { id: 'inbox', name: t('Inbox'), auto: true, notes: inbox(book.value) },
  { id: 'media', name: t('Media'), auto: true, notes: media(book.value) },
  ...book.value.folders.map((f) => ({ id: f.id, name: f.name, auto: false, notes: inFolder(book.value, f.id) })),
])
const style = computed(() => ({
  '--dx': `${offset.value.x}px`,
  '--dy': `${offset.value.y}px`,
  '--shift': `${panels.shift('scrapbook')}px`,
  zIndex: panels.layer('scrapbook'),
}))

/** One change; the answer is the scrapbook as it now is. */
function change(what: ScrapbookChange, params: Record<string, unknown>): Promise<boolean> {
  return store.change(what, params)
}

/** Tell a screen reader, and anybody looking, what just happened in the panel. */
function say(text: string) {
  said.value = ''
  void nextTick(() => (said.value = text))
}

// ------------------------------------------------------------------------------------------------- notes and pictures
async function jot() {
  const text = jotText.value.trim()
  if (!text) return
  if (await change('scrapbook_jot', { text })) {
    jotText.value = ''
    open.value = { ...open.value, inbox: true }
    say(t('Note added to the Inbox.'))
  }
}

async function addPicture(file: File, text = '') {
  if (!file.type.startsWith('image/')) return props.session.notice(t('Only a picture can become a note.'), 'warning')
  if (await change('scrapbook_add_image', { image: await fileToBase64(file), text })) {
    open.value = { ...open.value, inbox: true }
    say(t('Picture added to the Inbox.'))
  }
}

function onJotKey(event: KeyboardEvent) {
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    void jot()
  }
}

/** A picture pasted into the jot field becomes a note with what is written there as its text (D2101). */
function onJotPaste(event: ClipboardEvent) {
  const file = [...(event.clipboardData?.files ?? [])].find((f) => f.type.startsWith('image/'))
  if (!file) return
  event.preventDefault()
  const text = jotText.value.trim()
  jotText.value = ''
  void addPicture(file, text)
}

/** Files dragged in from outside, not a note of hers: the outline that says a picture can be dropped. */
const bringsFiles = (event: DragEvent) => [...(event.dataTransfer?.types ?? [])].includes('Files')

function onPanelDragOver(event: DragEvent) {
  if (!bringsFiles(event)) return
  event.preventDefault()
  dropping.value = true
}

function onDrop(event: DragEvent) {
  dropping.value = false
  const files = [...(event.dataTransfer?.files ?? [])].filter((f) => f.type.startsWith('image/'))
  if (!files.length) return
  event.preventDefault()
  for (const file of files) void addPicture(file)
}

function onPicked(event: Event) {
  const input = event.target as HTMLInputElement
  for (const file of input.files ?? []) void addPicture(file)
  input.value = ''
}

async function picture(note: ScrapbookNote) {
  if (!note.image || pictures.value[note.image]) return
  const data = await props.session.scrapbookImage(note.image)
  if (data !== false) pictures.value = { ...pictures.value, [note.image]: data }
}

function select(id: string) {
  selected.value = selected.value === id ? null : id
  const now = note.value
  draft.value = now?.text ?? ''
  if (now) void picture(now)
}

/** The text is kept when it loses the focus, and while she types, once she pauses (a drag of the header keeps the focus
 * where it is, so the blur alone would not do). */
let typingTimer: ReturnType<typeof setTimeout> | undefined
function typed() {
  clearTimeout(typingTimer)
  typingTimer = setTimeout(() => void saveText(), 800)
}

async function saveText() {
  clearTimeout(typingTimer)
  const now = note.value
  if (!now || draft.value === now.text) return
  if (!(await change('scrapbook_edit', { note: now.id, text: draft.value }))) draft.value = now.text
}

/** Removed at once, with Undo for 10 seconds (D2101): Undo makes it again from what it was. */
async function remove(now: ScrapbookNote) {
  const kept = now.image ? (pictures.value[now.image] ?? (await props.session.scrapbookImage(now.image)) ?? null) : null
  if (!(await change('scrapbook_remove', { note: now.id }))) return
  selected.value = null
  removed.value = { note: now, picture: kept === false ? null : kept }
  clearTimeout(undoTimer)
  undoTimer = setTimeout(() => (removed.value = null), 10_000)
  say(t('Note removed.'))
}

async function undoRemove() {
  const was = removed.value
  removed.value = null
  clearTimeout(undoTimer)
  if (!was) return
  const before = new Set(book.value.notes.map((n) => n.id))
  const made = was.picture !== null
    ? await change('scrapbook_add_image', { image: was.picture, text: was.note.text })
    : await change('scrapbook_jot', { text: was.note.text })
  const back = made ? book.value.notes.find((n) => !before.has(n.id)) : undefined
  if (!back) return
  if (was.note.folder) await change('scrapbook_file', { note: back.id, folder: was.note.folder })
  for (const pin of was.note.pins) await change('scrapbook_pin', { note: back.id, element: pin.element, quote: pin.quote })
  selected.value = back.id
  draft.value = back.text
  say(t('Note put back.'))
}

// ------------------------------------------------------------------------------------------------------------ folders
function newFolder() {
  menu.value = null
  naming.value = { id: null, name: '' }
}

async function saveFolderName() {
  const was = naming.value
  if (!was) return
  const name = was.name.trim()
  naming.value = null
  if (!name) return
  if (was.id === null) {
    if (await change('scrapbook_make_folder', { name })) say(t('Folder {name} made.', { name }))
  } else await change('scrapbook_rename_folder', { folder: was.id, name })
}

async function removeFolder(id: string) {
  folderMenu.value = null
  if (await change('scrapbook_remove_folder', { folder: id })) say(t('Folder removed; its notes are in the Inbox.'))
}

async function moveTo(now: ScrapbookNote, folder: string | null) {
  if (now.folder === folder) return
  await change('scrapbook_file', { note: now.id, folder })
}

/** A note dragged over a folder (D2101): the Inbox or one of hers takes it; Media, which is made of the pictures, does
 * not. */
const bringsNote = (event: DragEvent) => [...(event.dataTransfer?.types ?? [])].includes(NOTE_TYPE)

function onFolderDragOver(event: DragEvent, folder: string) {
  if (!bringsNote(event) || folder === 'media') return
  event.preventDefault()
  if (event.dataTransfer) event.dataTransfer.dropEffect = 'move'
  over.value = folder
}

function onFolderDragLeave(event: DragEvent, folder: string) {
  const to = event.relatedTarget as Node | null
  if (over.value === folder && !(to && (event.currentTarget as HTMLElement).contains(to))) over.value = null
}

async function onFolderDrop(event: DragEvent, folder: string) {
  over.value = null
  const id = event.dataTransfer?.getData(NOTE_TYPE) || event.dataTransfer?.getData('text/plain')
  const now = book.value.notes.find((n) => n.id === id)
  if (!now || folder === 'media') return
  event.preventDefault()
  event.stopPropagation()
  await moveTo(now, folder === 'inbox' ? null : folder)
}

function openFolderMenu(event: MouseEvent, id: string) {
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  folderMenu.value = { id, x: rect.right - 180, y: rect.bottom + 4 }
}

// ------------------------------------------------------------------------------------------------- places and sharing
/** Edit ▸ Pin to Selection, Alt+P, and ＋ Place (D1119): the note selected here, to the words selected in the document;
 * `given` is what the frame read before the panel took the focus. */
async function pin(given?: ScrapbookPin | null) {
  const now = note.value
  if (!now) return props.session.notice(t('Select a note to pin it to the words you selected.'), 'info')
  if (!props.host) return props.session.notice(t('Pinning is not here yet in this app.'), 'warning')
  const spot = given ?? props.host.selection()
  if (!spot) return props.session.notice(t('Select the words to pin the note to first.'), 'warning')
  if (await change('scrapbook_pin', { note: now.id, element: spot.element, quote: spot.quote })) say(t('Note pinned.'))
}

async function unpin(now: ScrapbookNote, spot: ScrapbookPin) {
  await change('scrapbook_unpin', { note: now.id, element: spot.element, quote: spot.quote })
}

/** Share into document (D2124): a copy where the cursor is, as her own edit; the note keeps a mark only she sees. */
async function share(now: ScrapbookNote) {
  if (!props.host) return props.session.notice(t('Sharing is not here yet in this app.'), 'warning')
  const data = now.image ? (pictures.value[now.image] ?? (await props.session.scrapbookImage(now.image))) : null
  if (data === false) return
  if (!(await props.host.share({ text: now.text, picture: data ?? null }))) return
  await change('scrapbook_mark_shared', { note: now.id })
  say(t('A copy is in the document.'))
}

const placeLabel = (spot: ScrapbookPin) => (props.host ? props.host.label(spot) : spot.quote ? `“${spot.quote}”` : spot.element)
const alive = (spot: ScrapbookPin) => props.host?.alive(spot) ?? true
const when = (iso: string) => new Date(iso).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })

/** What the card of the note selected is given and does, the same in every list it shows in. */
const cardProps = computed(() => {
  const now = note.value!
  return {
    note: now,
    draft: draft.value,
    picture: now.image && pictures.value[now.image] ? pictureUrl(pictures.value[now.image]!) : null,
    folders: book.value.folders,
    alive,
    label: placeLabel,
    canGo: props.host !== null,
    when,
  }
})
const cardEvents = {
  'update:draft': (text: string) => (draft.value = text),
  typed,
  save: () => void saveText(),
  pin: () => void pin(),
  share: () => note.value && void share(note.value),
  unpin: (spot: ScrapbookPin) => note.value && void unpin(note.value, spot),
  go: (spot: ScrapbookPin) => props.host?.goTo(spot),
  move: (folder: string | null) => note.value && void moveTo(note.value, folder),
  remove: () => note.value && void remove(note.value),
}

// ------------------------------------------------------------------------------------------------------ the panel
function openMenu() {
  const rect = menuButton.value?.getBoundingClientRect()
  menu.value = menu.value ? null : { x: (rect?.right ?? 0) - 230, y: (rect?.bottom ?? 0) + 4 }
}

function addPictureFromMenu() {
  menu.value = null
  filePick.value?.click()
}

async function exportNotes() {
  menu.value = null
  const file = await props.session.exportPrivateNotes()
  if (file !== false) await downloadBase64(file.filename, file.content_type, file.data)
}

function onKey(event: KeyboardEvent) {
  moveKey(event)
  if (event.key === 'Escape' && !menu.value && !folderMenu.value) {
    event.stopPropagation()
    emit('close')
  }
}

/** Ctrl+Alt+J (Edit ▸ Jot to Scrapbook…): the cursor into the jot field. */
async function focusJot() {
  panels.front('scrapbook')
  await nextTick()
  jotField.value?.focus()
}

// a flag asks: the notes pinned there; with one of them only, its card is open at once
watch(
  pinnedHere,
  (notes) => {
    if (!notes) return
    query.value = ''
    if (notes.length === 1 && selected.value !== notes[0]!.id) select(notes[0]!.id)
  },
  { immediate: true },
)
watch(query, (words) => {
  if (words.trim() && store.state.pinnedTo !== null) store.showPinned(null)
})

onMounted(() => {
  panels.front('scrapbook')
  root.value?.focus({ preventScroll: true }) // Esc and the panel's keys work at once, as in Search & replace
  void store.load()
  window.addEventListener('resize', refit)
})
onBeforeUnmount(() => {
  panels.close('scrapbook')
  clearTimeout(undoTimer)
  void saveText()
  window.removeEventListener('resize', refit)
})

defineExpose({ focusJot, pin, front: () => panels.front('scrapbook') })
</script>

<template>
  <aside
    ref="root"
    class="scrapbook"
    :class="{ moving, dropping }"
    :style="style"
    :aria-label="t('Scrapbook')"
    data-testid="scrapbook-panel"
    data-region="scrapbook"
    tabindex="-1"
    @keydown="onKey"
    @pointerdown.capture="panels.front('scrapbook')"
    @focusin="panels.front('scrapbook')"
    @dragover="onPanelDragOver"
    @dragleave.self="dropping = false"
    @drop="onDrop"
  >
    <header @pointerdown="startMove">
      <svg class="grip" viewBox="0 0 10 16" width="10" height="16" aria-hidden="true"><circle cx="2.5" cy="3" r="1.4" /><circle cx="7.5" cy="3" r="1.4" /><circle cx="2.5" cy="8" r="1.4" /><circle cx="7.5" cy="8" r="1.4" /><circle cx="2.5" cy="13" r="1.4" /><circle cx="7.5" cy="13" r="1.4" /></svg>
      <h2>{{ t('Scrapbook') }}</h2>
      <button ref="menuButton" type="button" class="icon" :aria-label="t('More')" aria-haspopup="menu" :aria-expanded="menu !== null" @click="openMenu">⋯</button>
      <button type="button" class="icon" :aria-label="t('Close')" @click="emit('close')">✕</button>
    </header>

    <Popover v-if="menu" :x="menu.x" :y="menu.y" :width="230" :label="t('More')" :anchor="menuButton" @close="menu = null">
      <div v-menu-keys class="menu" role="menu">
        <button type="button" role="menuitem" @click="newFolder">{{ t('New folder…') }}</button>
        <button type="button" role="menuitem" @click="addPictureFromMenu">{{ t('Add picture…') }}</button>
        <div class="sep" />
        <button type="button" role="menuitem" @click="exportNotes">{{ t('Export my private notes…') }}</button>
      </div>
    </Popover>
    <Popover v-if="folderMenu" :x="folderMenu.x" :y="folderMenu.y" :width="180" :label="t('Folder')" @close="folderMenu = null">
      <div v-menu-keys class="menu" role="menu">
        <button type="button" role="menuitem" @click="((naming = { id: folderMenu.id, name: book.folders.find((f) => f.id === folderMenu?.id)?.name ?? '' }), (folderMenu = null))">{{ t('Rename…') }}</button>
        <button type="button" role="menuitem" @click="removeFolder(folderMenu.id)">{{ t('Remove folder') }}</button>
      </div>
    </Popover>
    <input ref="filePick" type="file" accept="image/*" multiple hidden @change="onPicked">

    <div class="body">
      <label class="search-field">
        <span class="sr-only">{{ t('Search the scrapbook') }}</span>
        <input v-model="query" type="search" :placeholder="t('Search the scrapbook …')" data-testid="scrapbook-search">
      </label>

      <div role="status">
        <p v-if="removed" class="undo">
          {{ t('Note removed') }} · <button type="button" class="link" @click="undoRemove">{{ t('Undo') }}</button>
        </p>
      </div>

      <section v-if="pinnedHere && !searching" class="pinned" data-testid="scrapbook-pinned">
        <div class="folder-head">
          <b class="grow">{{ t('Pinned here') }}</b>
          <span class="count">{{ pinnedHere.length }}</span>
          <button type="button" class="link" @click="store.showPinned(null)">{{ t('Show all') }}</button>
        </div>
        <ul class="notes" :aria-label="t('Pinned here')">
          <li v-for="one in pinnedHere" :key="one.id">
            <ScrapbookRow :note="one" :selected="one.id === selected" @select="select(one.id)" />
            <ScrapbookCard v-if="one.id === selected && note" v-bind="cardProps" v-on="cardEvents" />
          </li>
          <li v-if="!pinnedHere.length" class="empty">{{ t('No note of yours is pinned here any more.') }}</li>
        </ul>
      </section>

      <ul v-else-if="searching" class="notes" :aria-label="t('Found')">
        <li v-for="one in found" :key="one.id">
          <ScrapbookRow :note="one" :selected="one.id === selected" @select="select(one.id)" />
          <ScrapbookCard v-if="one.id === selected && note" v-bind="cardProps" v-on="cardEvents" />
        </li>
        <li v-if="!found.length" class="empty">{{ t('No note has these words.') }}</li>
      </ul>

      <template v-else>
        <section
          v-for="group in groups"
          :key="group.id"
          class="folder"
          :class="{ over: over === group.id }"
          :data-folder="group.name"
          @dragover="onFolderDragOver($event, group.id)"
          @dragleave="onFolderDragLeave($event, group.id)"
          @drop="onFolderDrop($event, group.id)"
        >
          <div class="folder-head">
            <button type="button" class="toggle" :aria-expanded="isOpen(group.id)" @click="open[group.id] = !isOpen(group.id)">
              <span class="chevron" aria-hidden="true">{{ isOpen(group.id) ? '▾' : '▸' }}</span>
              <span class="mark" :class="{ auto: group.auto }" aria-hidden="true" />
              <b>{{ group.name }}</b>
              <i v-if="group.auto" class="auto-word">{{ t('auto') }}</i>
            </button>
            <span class="count">{{ group.notes.length }}</span>
            <button v-if="!group.auto" type="button" class="icon small" :aria-label="t('Folder {name}', { name: group.name })" @click="openFolderMenu($event, group.id)">⋯</button>
          </div>
          <ul v-if="isOpen(group.id)" class="notes">
            <li v-for="one in group.notes" :key="one.id">
              <ScrapbookRow :note="one" :selected="one.id === selected" @select="select(one.id)" />
              <ScrapbookCard v-if="one.id === selected && note" v-bind="cardProps" v-on="cardEvents" />
            </li>
            <li v-if="!group.notes.length" class="empty">{{ group.id === 'inbox' ? t('Nothing here yet. Jot a note below.') : t('Empty') }}</li>
          </ul>
        </section>
        <form v-if="naming" class="naming" @submit.prevent="saveFolderName">
          <input v-model="naming.name" type="text" maxlength="80" :aria-label="t('Name of the folder')" :placeholder="t('Name of the folder')" @keydown.esc.stop="naming = null" @blur="saveFolderName">
        </form>
        <button v-else type="button" class="link new" @click="newFolder">{{ t('+ New folder') }}</button>
      </template>
    </div>

    <footer>
      <textarea
        ref="jotField"
        v-model="jotText"
        class="jot"
        rows="2"
        :aria-label="t('Jot something')"
        :placeholder="t('Jot something …')"
        data-testid="scrapbook-jot"
        @keydown="onJotKey"
        @paste="onJotPaste"
      />
    </footer>
    <p class="sr-only" role="status" data-testid="scrapbook-said">{{ said }}</p>
  </aside>
</template>

<style scoped>
.scrapbook {
  position: fixed;
  /* over History & Chat, as wide as it, from under the toolbar to the status bar (D1120): the frame says where that is
   * (`--float-top`, `--float-bottom`); `--shift` is how far the one on top of another is moved, `--dx`/`--dy` how far
   * the person moved it */
  top: calc(var(--float-top, 126px) + var(--shift, 0px) + var(--dy, 0px));
  right: calc(var(--shift, 0px) - var(--dx, 0px));
  bottom: calc(var(--float-bottom, 36px) - var(--dy, 0px));
  width: 340px;
  max-width: calc(100vw - 16px);
  display: flex;
  flex-direction: column;
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--line);
  border-radius: var(--radius-floating);
  box-shadow: var(--shadow);
  font-size: 13px;
  overflow: hidden;
}
.scrapbook.dropping {
  outline: 2px dashed var(--iris);
  outline-offset: -6px;
}
header {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 10px 12px 8px 14px;
  border-bottom: 1px solid var(--line);
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.moving header {
  cursor: grabbing;
}
.grip {
  flex: none;
  margin-right: 6px;
  fill: var(--muted);
}
header h2 {
  flex: 1;
  margin: 0;
  font-size: 15px;
  font-weight: 600;
}
.icon {
  border: 0;
  background: none;
  color: var(--muted);
  font: inherit;
  font-size: 15px;
  padding: 2px 6px;
  border-radius: 6px;
  cursor: pointer;
}
.icon:hover {
  background: var(--mist);
  color: var(--ink);
}
.icon.small {
  font-size: 13px;
}
.body {
  flex: 1;
  overflow-y: auto;
  padding: 10px 12px;
  display: grid;
  gap: 6px;
  align-content: start;
  color: var(--ink);
}
.search-field input,
.naming input,
.jot {
  width: 100%;
  box-sizing: border-box;
  border: 1px solid var(--line-field, var(--line));
  border-radius: 8px;
  padding: 6px 10px;
  font: inherit;
  background: var(--surface);
  color: var(--text);
}
.folder.over {
  border-radius: 8px;
  background: color-mix(in srgb, var(--iris) 10%, transparent);
  outline: 1.5px dashed var(--iris);
}
.folder-head {
  display: flex;
  align-items: center;
  gap: 6px;
}
.toggle {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  border: 0;
  background: none;
  padding: 3px 0;
  font: inherit;
  color: var(--ink);
  cursor: pointer;
  text-align: left;
}
.chevron {
  width: 10px;
  color: var(--muted);
}
.mark {
  width: 16px;
  height: 12px;
  border: 1.2px solid var(--ink);
  border-radius: 3px;
}
.mark.auto {
  border-style: dashed;
}
.auto-word,
.count,
.meta,
.empty {
  color: var(--muted);
}
.notes {
  list-style: none;
  margin: 0;
  padding: 0 0 0 14px;
  display: grid;
  gap: 2px;
}
.grow {
  flex: 1;
}
.link {
  border: 0;
  background: none;
  padding: 0;
  font: inherit;
  color: var(--iris);
  font-weight: 600;
  cursor: pointer;
}
.link.new {
  justify-self: start;
  color: var(--muted);
  font-weight: 400;
}
.undo {
  margin: 0;
  padding: 6px 10px;
  border-radius: 8px;
  background: var(--mist);
}
footer {
  padding: 8px 12px 12px;
}
.jot {
  resize: none;
}
.menu {
  display: grid;
}
.menu button {
  border: 0;
  background: none;
  text-align: left;
  padding: 6px 10px;
  font: inherit;
  color: var(--text);
  border-radius: 6px;
  cursor: pointer;
}
.menu button:hover {
  background: var(--mist);
}
.sep {
  height: 1px;
  margin: 4px 6px;
  background: var(--line);
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
@media (max-width: 720px) {
  .scrapbook {
    top: auto;
    left: calc(8px + var(--dx, 0px));
    right: calc(8px - var(--dx, 0px));
    bottom: calc(8px - var(--dy, 0px));
    width: auto;
    max-width: none;
    max-height: 70vh;
  }
}
</style>
