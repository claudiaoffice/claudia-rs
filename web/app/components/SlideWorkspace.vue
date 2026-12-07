<script setup lang="ts">
import { slidesScrapbookHost } from '~/lib/scrapbook-slides'
import { oneObjectOnly } from '~/lib/fits/conditions'
import { lookOnly } from '~/lib/replay'
import { liveDeck } from '~/lib/frozen'
// A presentation: the slide, the tool bar to put things on it, the slides along the bottom and the panel.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { placeSaid } from '~/lib/objects-list'
import { insertFrame } from '~/lib/geometry'
import type { PictureImport } from '~/lib/images'
import type { SlideSession } from '~/lib/slide-session'
import { pasteAsPlainText, pasteRefusedNotice } from '~/lib/clipboard'
import type { Reason, Thing } from '~/lib/fits/facts'
import type { ContextMenuOf, Handler, Handlers } from '~/lib/menus/assemble'
import { useMenus, windowFacts } from '~/lib/menus/use-menus'
import { referenceHandlers } from '~/lib/menus/reference-handlers'
import { notYet, frameScrapbook, windowHandlers } from '~/lib/menus/window-handlers'
import { turns } from '~/lib/groups'
import { useI18n } from '~/lib/i18n'
import { objectStyleHost, type ObjectStyling } from '~/lib/object-style-host'
import { hintOf, searchShortcuts } from '~/lib/shortcuts'
import { looksOf, type ContentsHost } from '~/lib/contents'
import type { Show } from '~/lib/references'
import { hasHeadingStyles, headingsNumbered, type NumberingHost } from '~/lib/numbering'
import { useGrid } from '~/lib/grid'
import { marksFor, slideSearchHost } from '~/lib/slide-search-host'
import { useSearch } from '~/lib/use-search'
import { useTheme } from '~/lib/theme'
import { presentShortcuts } from '~/lib/present-keys'
import { useNotesShown } from '~/lib/show-prefs'
import { formatTime } from '~/lib/show-time'
import DocumentFrame from './DocumentFrame.vue'
import SlideCanvas from './SlideCanvas.vue'
import ImageImportDialog from './ImageImportDialog.vue'
import PrintPreview from './PrintPreview.vue'
import PresentShow from './PresentShow.vue'
import SlideView from './SlideView.vue'
import SlideNotes from './SlideNotes.vue'
import SearchPanel from './SearchPanel.vue'
import LayoutBand from './LayoutBand.vue'
import LayoutPanel from './LayoutPanel.vue'
import NewLayoutDialog from './NewLayoutDialog.vue'
import BuiltInLayoutDialog from './BuiltInLayoutDialog.vue'
import LayoutPicker from './LayoutPicker.vue'
import LayoutOffer from './LayoutOffer.vue'
import UpdateLayoutDialog from './UpdateLayoutDialog.vue'
import type { Preview } from '~/lib/layout-preview'
import { canBePlaceholder, markedSaid, stripLabel } from '~/lib/layout-editor'
import { slideSource } from '~/lib/print/source'
import { usePrint } from '~/lib/print/use-print'

const props = defineProps<{ session: SlideSession }>()
const emit = defineEmits<{ leave: [opts?: { startFresh?: boolean }] }>()

const session = props.session
const state = session.state
const { dark, toggle: toggleDark } = useTheme()
// `t` stays this bare (never `i18n.t`): `scripts/extract_i18n.py`'s own regex only recognises an unqualified
// `t(...)` call (`obj.t(...)` is deliberately excluded, the same way `format(...)` is) -- see its docstring.
const { t, locale, choose } = useI18n()
const { shown: gridShown, toggle: toggleGrid } = useGrid()
const frame = ref<InstanceType<typeof DocumentFrame> | null>(null)
const canvas = ref<InstanceType<typeof SlideCanvas> | null>(null)
const showImageDialog = ref(false)
/** The picture box (E10.27) Insert ▸ Image puts its picture into, when a double click on one opened it. */
const pictureBox = ref<string | null>(null)
function choosePicture(box: string) {
  pictureBox.value = box
  showImageDialog.value = true
}
/** The modal layer: creates had only the image dialog before the styles arrived. */
const dialog = ref<null | 'styles' | 'colours' | 'rename' | 'list-start' | 'numbering' | 'agenda' | 'change-theme' | 'change-template' | 'save-template' | 'new-layout' | 'name-layout' | 'update-preview' | 'built-in-layout'>(null)
/** Fonts… ▸ Used by: the style whose editor All Styles… opens with (E3.13). */
const styleToEdit = ref<string | undefined>()
function editStyle(style: string) {
  styleToEdit.value = style
  dialog.value = 'styles'
}
const EXPORT_FORMATS = [
  { value: 'pptx', get label() { return t('PowerPoint presentation (.pptx)') } },
  { value: 'odp', get label() { return t('OpenDocument presentation (.odp)') } },
]

const readonly = computed(() => lookOnly(state))
/** All Styles… and Palette… open for someone who may only look too (to read them), and say why nothing in them can be
 * changed (UX-69). */
watch(dialog, (open) => {
  if ((open === 'styles' || open === 'colours') && readonly.value) session.tellLookOnly()
})

// ------------------------------------------------------------------------------ the show and the notes (E10.2)
// Presenting is read-only and local (D340): a viewer may do it too, and it writes nothing to the document.
const { shown: notesShown, toggle: toggleNotes } = useNotesShown()
const notes = ref<InstanceType<typeof SlideNotes> | null>(null)
const presenting = ref<{ from: number } | null>(null)
const plan = computed(() => session.plan())
function present(from: 'start' | 'here') {
  if (!state.slides.length || printing.value) return
  presenting.value = { from: from === 'start' ? 0 : Math.max(here.value, 0) }
}
function endShow() {
  presenting.value = null
  canvas.value?.focus()
}
/** Rename the slide shown, or the tab that was double-clicked (D550): a reference in the chat keeps pointing at it. */
const renaming = ref<{ id: string; name: string } | null>(null)
function askRename(id: string = state.activeSlide) {
  const index = state.slides.findIndex((x) => x.id === id)
  if (readonly.value || index < 0) return
  renaming.value = { id, name: session.slideLabel(id, index) }
  dialog.value = 'rename'
}
async function rename(name: string) {
  const target = renaming.value
  dialog.value = null
  renaming.value = null
  if (target && name !== target.name) await session.renameThing(target.id, name)
}
/** The time chip wants the notes field in view: shown if it was hidden. */
async function planTime() {
  if (readonly.value) return
  notesShown.value = true
  await nextTick()
  void notes.value?.openTime()
}

// File ▸ Print… shows the pages in place of the slide (D906, D918), as in every app that prints (`lib/print/use-print.ts`).
// (A new presentation's language, D915, D917, is set by the server when it creates the document: UX-33.)
const { printing, preview, open: openPrint, close: closePrint} = usePrint(session, () => canvas.value?.focus())
const printSource = slideSource(session)
// ------------------------------------------------------------------------------ Search & replace (E10.19)
// The panel is one component for the three apps; this is the presentation's side of it: where it can look (all slides,
// this slide), how a match is named and gone to, and the marks the slide draws for what it found in the words of its
// objects. Ctrl+F and Ctrl+H work anywhere in the window except in a text field of its own, which keeps the browser's find.
const search = useSearch(() => !readonly.value, () => canvas.value?.focus())
const searchHost = slideSearchHost({ session, showNotes: () => (notesShown.value = true), t })
const searchMarks = computed(() => (search.open.value ? marksFor(search.view.value.matches, search.view.value.current, state.activeSlide) : []))
const openSearch = (replace = false) => search.openSearch(replace)

// The keys with rules of their own (Ctrl+H; Present's letter keys beside F5, D344); every menu entry's key comes from
// the definition (`DocumentFrame`, D1604).
const extraShortcuts = [
  ...searchShortcuts({ find: () => openSearch(), replace: () => openSearch(true), canReplace: () => !readonly.value && !printing.value }),
  ...presentShortcuts(t, { start: () => present('start'), here: () => present('here') }),
]
const styling: ObjectStyling = {
  get readOnly() {
    return session.readOnly
  },
  get styles() {
    return session.styleViews()
  },
  get roles() {
    return state.palette?.roles ?? []
  },
  get readings() {
    return state.palette?.readings ?? []
  },
  get selected() {
    return state.selected ? state.objects[state.selected] ?? null : null
  },
  get model() {
    return state.styleModel
  },
  get bodies() {
    return session.bodies()
  },
  applyStyle: (targets, style, slot) => session.applyStyle(targets, style, slot),
  changeStyle: (style, edit) => session.changeStyle(style, edit),
  deviateStyle: (parent, targets, slot, edit) => session.deviateStyle(parent, targets, slot, edit),
  renameStyle: (style, name) => session.renameStyle(style, name),
  checkCss: (text) => session.checkCss(text),
  setRole: (role, colour) => session.setRole(role, colour),
}
/** The Format menu's and the bar's host: the slot an object is mostly styled by (a text box's words, a shape's
 * outline, a picture's box). */
const styleHost = objectStyleHost(styling)
/** The bar's second picker, for a shape's words (D310: the outline and the label are two slots). */
const labelHost = objectStyleHost(styling, 'label')
const selectedKind = computed(() => (state.selected ? state.objects[state.selected]?.kind : undefined))

/** What the numbering manager works with (E9.22): the presentation's books, and the session's requests. */
const numberingHost = computed<NumberingHost>(() => ({
  schemes: state.schemes,
  lists: state.lists,
  styles: Object.values(state.styles),
  readOnly: readonly.value,
  newScheme: (like, name) => session.newScheme(like, name),
  changeScheme: (scheme) => session.changeScheme(scheme),
  resetScheme: (scheme) => session.resetScheme(scheme),
  removeScheme: (scheme) => session.removeScheme(scheme),
}))

// ------------------------------------------------------------------------------ references (step H)
/** Insert ▸ Cross-Reference…: the picker at the selected box (its words are taken first when they are being edited). */
const picker = ref<{ id: string; offset: number; x: number; y: number } | null>(null)
async function openPicker() {
  const place = await canvas.value?.referencePlace()
  if (place) picker.value = place
  else session.notice(t('Select a text box or a shape with words to put a reference into.'), 'warning')
}
async function putReference(target: string, show: Show) {
  const place = picker.value
  picker.value = null
  if (place) await session.insertReference(place.id, place.offset, target, show)
}
/** Edit ▸ Go to Target: to the slide of what the selected box's reference points at, and select it there. */
async function goToTarget() {
  const found = state.selected ? session.referenceIn(state.selected) : null
  const target = found && found.shown?.state !== 'broken' ? state.objects[found.field.target] : undefined
  if (!target) return
  await session.showSlide(target.anchor.holder)
  await session.select(target.id)
}

/** The agenda whose options are open (E9.31), and what the dialog works with: no levels (the slide titles are one
 * level) and slide numbers in place of page numbers. Remove takes the text box away. */
const agendaOf = ref<string | null>(null)
const agendaHost = computed<ContentsHost | null>(() => {
  const id = agendaOf.value
  const options = id ? state.objects[id]?.paragraph?.generated : null
  if (!id || !options) return null
  const entries = session.agendaOf(id) ?? []
  return {
    paragraph: id,
    options,
    entries,
    looks: looksOf(entries, Object.values(state.styles)),
    readOnly: readonly.value,
    set: (next) => session.setContents(id, next),
    remove: () => session.removeObject(id),
  }
})
function openAgenda(id: string) {
  agendaOf.value = id
  dialog.value = 'agenda'
}
/** Insert ▸ Agenda: one on the slide shown; with an agenda selected, its options. */
function insertAgenda() {
  const selected = state.selected
  if (selected && state.objects[selected]?.paragraph?.generated) openAgenda(selected)
  else void session.insertAgenda()
}

const listStart = () => String(state.lists.find((l) => l.id === session.selectedItem()?.list)?.start ?? 1)
function startListAt(value: string) {
  const start = Number.parseInt(value, 10)
  if (Number.isInteger(start) && start >= 1 && start <= 999999) {
    void session.startAt(start)
    dialog.value = null
  }
}

/** Put the colours the document started with back, as the server itself states them (no second copy to drift). */
async function resetPalette() {
  const started = state.palette?.builtin ?? []
  if (started.length && (await session.replacePalette(started))) dialog.value = null
}
const here = computed(() => state.slides.findIndex((s) => s.id === state.activeSlide))

// ------------------------------------------------------------------------------ the layout editor (E10.27)
// A layout opens in place of the slide, on the same canvas with the same tools (D1545); the tabs along the bottom list
// the layouts instead of the slides, and a panel beside the canvas edits the placeholders. Done or Escape go back.
const editing = computed(() => state.editing)
// The canvas takes the keys as soon as the editor is drawn, not once the server has heard where I am: an Escape pressed
// in between went to the menu, and the editor stayed open (the flaky e2e "Done and Escape return to the slide").
watch(
  () => !!state.editing,
  (on) => {
    if (on) canvas.value?.focus()
  },
  { flush: 'post' },
)
/** Open a layout (by default the slide's own); a built-in one is said to be built in and is not opened. */
/** The built-in layout that was asked for, which New layout… then copies (mock D). */
const builtIn = ref<{ id: string; name: string } | null>(null)
async function openLayout(layout?: string) {
  const opened = await session.editLayout(layout)
  if (opened === 'builtin') {
    const id = layout ?? state.layoutOf[state.editing?.from ?? state.activeSlide] ?? ''
    builtIn.value = { id, name: state.layouts.find((l) => l.id === id)?.name ?? '' }
    dialog.value = 'built-in-layout'
  } else if (opened === 'editing') canvas.value?.focus()
}
/** New layout…: of the built-in one just refused, else of the layout being edited or the slide's. */
function newLayout(fromBuiltIn = false) {
  if (!fromBuiltIn) builtIn.value = null
  dialog.value = 'new-layout'
}
function layoutMade() {
  dialog.value = null
  builtIn.value = null
  canvas.value?.focus()
}
/** The offer under the slide (E10.5, D1533): open while the slide shown follows a provisional layout nobody named. */
const offer = computed(() => session.offer())
/** Update layout · n slides: with more than one slide, the preview first (it changes nothing; Update in it does). */
const updatePreview = ref<Preview | null>(null)
async function updateInstead() {
  if ((offer.value?.slides ?? 0) > 1) {
    updatePreview.value = await session.updateLayoutPreview()
    if (updatePreview.value) dialog.value = 'update-preview'
    return
  }
  if (await session.updateLayoutInstead()) canvas.value?.focus()
}
function previewClosed(updated: boolean) {
  dialog.value = null
  updatePreview.value = null
  if (updated) canvas.value?.focus()
}
async function takeOfferBack() {
  if (await session.takeOfferBack()) canvas.value?.focus()
}
/** The layout chip (E10.5): Format ▸ Layout ▸ Choose Layout… opens its list. */
const layoutPicker = ref<InstanceType<typeof LayoutPicker> | null>(null)
async function closeLayout() {
  await session.leaveLayout()
  canvas.value?.focus()
}
/** Escape with nothing selected and nothing being written leaves the editor; the first Escape lets go of a selection.
 * It is heard wherever the keyboard is (on the whole page), not only on the slide: with the keyboard on the page around
 * it, Escape did nothing (UX-137). What has Escape of its own (a menu, a dialog, a field) keeps it. */
function escapeLayout(event: KeyboardEvent) {
  if (event.key !== 'Escape' || !state.editing || state.selection.length) return
  const target = event.target as HTMLElement | null
  if (target?.closest('input, textarea, select, [contenteditable="true"], [role="dialog"], .modal, [role="menu"]')) return
  event.preventDefault()
  void closeLayout()
}
// first, as the slide's own capture was: a selection is still there to be let go of before the slide's keys run
onMounted(() => window.addEventListener('keydown', escapeLayout, true))
onBeforeUnmount(() => window.removeEventListener('keydown', escapeLayout, true))
async function makePlaceholder() {
  const o = state.selected ? state.objects[state.selected] : undefined
  if (!o || !canBePlaceholder(o)) return
  const said = markedSaid(o)
  if (await session.makePlaceholder(o.id)) session.notice(said, 'info')
}
const count = computed(() => session.slideObjects(state.activeSlide).length)
/** The slides as they are now, drawn small above their tabs (UX-132): what is on each, at a glance. */
const deck = computed(() => liveDeck(session))

async function addText() {
  if (await session.addText(insertFrame('text', null, count.value))) canvas.value?.focus()
}
async function addShape(id: string) {
  const outline = state.library.find((s) => s.id === id) ?? state.shapes[id]
  if (await session.addShape(id, insertFrame('shape', outline?.aspect ?? null, count.value))) canvas.value?.focus()
}
async function addContainer(type: string) {
  if (await session.addContainer(type, insertFrame('container', null, count.value))) canvas.value?.focus()
}
function addPicture(picture: PictureImport, aspect: number): Promise<string | null> {
  return session.addImage({ ...picture, fit: true }, insertFrame('image', aspect, count.value, picture.natural))
}

// What the scrapbook needs of the slides (E16.7, D1108): the object or slide to pin to, sharing a copy onto a slide.
const scrapbookHost = slidesScrapbookHost(session, {
  addText: (words) => session.addText(insertFrame('text', null, count.value), words),
  insertPicture: (picture, aspect) => addPicture(picture, aspect),
})

/** The picture of the dialog into the picture box it was opened for: the box keeps its frame, the picture fills it. */
function putPicture(picture: PictureImport): Promise<string | null> {
  return pictureBox.value ? session.fillPictureBox(pictureBox.value, picture) : Promise.resolve(null)
}
function imageInserted() {
  showImageDialog.value = false
  pictureBox.value = null
  canvas.value?.focus()
}
async function remove() {
  if (state.selection.length > 1) await session.removeObjects(state.selection)
  else if (state.selected) await session.removeObject(state.selected)
  canvas.value?.focus()
}

/** Copy/Cut act on the picture selected (D1229), else on whatever the browser still has selected; Paste puts a picture that
 * was cut or copied on the slide, else it only does anything while a text frame is in edit
 * mode (`document.activeElement` is then its contenteditable) — same honest limit `lib/clipboard.ts` documents: a
 * shape or an unselected canvas has no text to paste into, and the menu click quietly does nothing, same as a
 * native paste finding nowhere to land. */
async function pasteFromClipboard() {
  if (await canvas.value?.paste()) return // a picture that was cut or copied (D1229)
  if ((await pasteAsPlainText(document.activeElement)) === 'refused') pasteRefusedNotice((text, kind) => session.notice(text, kind))
}

// ------------------------------------------------------------------------------ menus (D1644)
// The menus and context menus are the definition's (`menus.generated.ts`); what is true now says what fits (`fits/`),
// and these handlers say what each entry does here.
/** What is selected, for what fits (D1601): the object on the slide, with whether its words are a list's item. */
function selectionNow(): Thing[] {
  const chosen = state.selection.map((id) => state.objects[id]).filter((o) => !!o)
  // Arrange takes the selection as a block (D1745): it is at the front when nothing else lies in front of any of it
  const places = chosen.map((o) => session.stackPlace(o.id))
  const at = places.every((p) => p) ? (places as { place: number; of: number }[]) : null
  const front = !at || at.every((p) => p.place < chosen.length)
  const back = !at || at.every((p) => p.place >= p.of - chosen.length)
  return chosen.map((o) => {
    const holdsText = o.kind !== 'image' && o.kind !== 'chart'
    const group = o.kind === 'group'
    const free = !!state.editing && canBePlaceholder(o)
    return { kind: 'object', holdsText: holdsText && !group, canTurn: turns(state, o.id), onGrid: !!o.snap, listItem: holdsText && !group && !!session.selectedItem(), front, back, group, free }
  })
}
/** Arrange (E10.33, D1741): the selected objects in front of all the others, or behind them, keeping their order
 * among themselves (D1745). */
function restack(to: 'front' | 'back') {
  if (state.selection.length) void session.restackObjects(state.selection, to)
}
/** Where the one selected object lies in its stack, for the status line: "2 of 4 from the front" (D1740). */
const objectPlace = computed(() => placeSaid(t, state.selected ? session.stackPlace(state.selected) : null))
const oneOnly = () => oneObjectOnly(state.selection.length > 1, t)
const styleNotNow = () => oneOnly() ?? (state.selected && state.objects[state.selected]?.kind === 'group' ? t('A group has no style of its own; its objects keep theirs.') : null)
/** What the key of an Arrange entry that is not shown says (D1604): a viewer may not arrange; the selected object lies
 * there already. Nothing selected: the condition's own sentence. */
function alreadyThere(to: 'front' | 'back'): Partial<Record<Reason, string>> {
  const role = t('Only editors and owners can group or arrange objects.')
  if (state.selection.length > 1) {
    return { role, selection: to === 'front' ? t('The selected objects are already in front') : t('The selected objects are already at the back') }
  }
  const o = state.selected ? state.objects[state.selected] : undefined
  if (!o) return { role }
  const name = o.name || t('This object')
  return { role, selection: to === 'front' ? t('{name} is already in front', { name }) : t('{name} is already at the back', { name }) }
}
const onSlide = () => (state.activeSlide ? null : t('Show a slide first.'))
const shape = (id: string): Handler => ({
  run: () => void addShape(id),
  notNow: () => (state.library.some((s) => s.id === id) ? null : t('This server offers no such shape.')),
})
const handlers = computed<Handlers>(() => ({
  ...windowHandlers({
    t,
    open: (name) => frame.value?.openDialog(name),
    leave: (opts) => emit('leave', opts),
    print: openPrint,
    history: { undo: () => session.undo(), redo: () => session.redo(), undoLabel: () => (state.canUndo ? state.undoLabel : ''), redoLabel: () => (state.canRedo ? state.redoLabel : '') },
    paste: () => void pasteFromClipboard(),
    search: () => openSearch(),
    panel: { open: () => frame.value?.isPanelOpen() ?? true, toggle: () => frame.value?.togglePanel() },
    scrapbook: frameScrapbook(() => frame.value),
    replay: { start: () => frame.value?.replayHistory(), notNow: () => (state.entries.length > 0 && state.status === 'open' ? null : t('There is no history to replay yet.')) },
    back: () => session.goBack(),
    theme: { on: dark, toggle: toggleDark },
    ask: (text) => frame.value?.ask(text),
    help: (mode) => frame.value?.openHelp(mode),
    language: { current: () => locale.value, choose },
  }),
  'format.describe': { run: () => canvas.value?.openDescribe(), notNow: oneOnly },
  'edit.select-all-objects': { run: () => void canvas.value?.selectAll() },
  'edit.select-next-object': { run: () => void canvas.value?.stepObject(1) },
  'edit.select-previous-object': { run: () => void canvas.value?.stepObject(-1) },
  'edit.reference': { run: () => void frame.value?.referenceThing(state.selected ?? state.activeSlide), notNow: oneOnly },
  'edit.go-to-target': { run: () => void goToTarget(), notNow: () => (state.selected && session.referenceIn(state.selected) ? null : t('There is no reference here.')) },
  ...referenceHandlers(t, null),
  'edit.rename-slide': { run: () => askRename(), notNow: onSlide },
  'edit.delete-slide': { run: () => void session.removeSlide(), notNow: onSlide },
  'edit.edit-text': { run: () => void canvas.value?.beginEdit(), notNow: oneOnly },
  'edit.delete': { run: () => void remove() },
  'edit.release-from-grid': { run: () => void (state.selected && session.setSnap?.(state.selected, false)) },
  'insert.cross-reference': { run: () => void openPicker() },
  'insert.contents': { run: () => insertAgenda(), notNow: onSlide },
  'edit.image': { run: () => (showImageDialog.value = true) },
  'edit.text-box': { run: () => void addText() },
  'insert.shape.circle': shape('circle'),
  'insert.shape.rectangle': shape('rectangle'),
  'insert.shape.triangle': shape('triangle'),
  ...Object.fromEntries(['latex', 'mermaid', 'typst'].map((type) => [`insert.container.${type}`, { run: () => void addContainer(type) }])),
  'edit.new-slide': { run: () => void session.addSlide() },
  'format.apply-style': { run: () => canvas.value?.openStyleMenu(undefined, 'apply'), notNow: styleNotNow },
  'format.look': { run: () => canvas.value?.openStyleMenu(), notNow: styleNotNow },
  'format.all-styles': { run: () => (dialog.value = 'styles') },
  'format.rotate-by': { run: () => canvas.value?.openRotateBy() },
  'format.group': { run: () => void session.group(state.selection), why: { role: t('Only editors and owners can group or arrange objects.') } },
  'format.ungroup': { run: () => void (state.selected && session.ungroup(state.selected)), why: { role: t('Only editors and owners can group or arrange objects.') } },
  'format.bring-to-front': {
    run: () => restack('front'),
    get why() {
      return alreadyThere('front')
    },
  },
  'format.send-to-back': {
    run: () => restack('back'),
    get why() {
      return alreadyThere('back')
    },
  },
  // offered to editors, as the rest of Arrange; a viewer opens the list by a right press or Shift+F10 (no grips)
  'format.objects-here': { run: () => void canvas.value?.objectsHere(), notNow: oneOnly },
  'format.bulleted-list': { run: () => void session.makeList('bullets'), checked: () => session.selectedScheme() === 'bullets' },
  'format.numbered-list': { run: () => void session.makeList('numbers'), checked: () => session.selectedScheme() === 'numbers' },
  'format.list-continue': { run: () => void session.continueList(), notNow: () => (session.canContinue() ? null : t('There is no list before this one to go on from.')) },
  'format.list-start': { run: () => (dialog.value = 'list-start') },
  'format.list-indent': { run: () => void session.indent(1) },
  'format.list-outdent': { run: () => void session.indent(-1) },
  'format.number-headings': {
    run: () => void session.numberHeadings(!headingsNumbered(Object.values(state.styles))),
    checked: () => headingsNumbered(Object.values(state.styles)),
    notNow: () => (hasHeadingStyles(Object.values(state.styles)) ? null : t('No style gives a heading level here.')),
  },
  'format.all-numbering': { run: () => (dialog.value = 'numbering') },
  'format.colours': { run: () => (dialog.value = 'colours') },
  'view.authors': notYet(t), // creates tracks no per-object authorship yet
  'view.grid': { run: () => toggleGrid(), checked: () => gridShown.value },
  'view.speaker-notes': { run: () => toggleNotes(), checked: () => notesShown.value },
  'view.present-here': { run: () => present('here'), notNow: () => (state.slides.length ? null : t('There is no slide to show.')) },
  'view.present-start': { run: () => present('start'), notNow: () => (state.slides.length ? null : t('There is no slide to show.')) },
  'edit.slide-time': { run: () => void planTime(), notNow: onSlide },
  // Format ▸ Template (E10.4, D1539): the two changes are for editors, saving a template is an export (D1537)
  'format.change-theme': { run: () => (dialog.value = 'change-theme') },
  'format.change-template': { run: () => (dialog.value = 'change-template') },
  'format.save-as-template': { run: () => (dialog.value = 'save-template') },
  // Format ▸ Layout (E10.27): an older server lists no layouts
  'format.edit-layout': { run: () => void openLayout(), notNow: () => (state.layouts.length ? null : t('This server cannot edit layouts.')) },
  'format.make-placeholder': { run: () => void makePlaceholder() },
  'format.choose-layout': { run: () => void layoutPicker.value?.open(), notNow: () => (!state.layouts.length ? t('This server cannot edit layouts.') : state.editing ? t('Close the layout first.') : null) },
  'format.new-layout': { run: () => newLayout(), notNow: () => (state.layouts.length ? null : t('This server cannot edit layouts.')) },
}))

const menus = useMenus('creates', {
  handlers: () => handlers.value,
  facts: () => windowFacts(state, { selection: selectionNow(), slides: state.slides.length, objectsHere: count.value, references: true, desktop: frame.value?.inDesktopApp(), previewing: printing.value }),
  notice: (why) => session.notice(why, 'info'),
})
/** A context menu of this window: what fits the thing pressed, by the definition. */
const menuOf: ContextMenuOf = (id, own) => menus.value.context(id, own)

/** A right press on a slide's tab: the slide is shown, and its menu opens, the same as the slide's own (D1619). */
const tabMenu = ref<{ x: number; y: number; id: string } | null>(null)
async function openTabMenu(event: MouseEvent, id: string) {
  await session.showSlide(id)
  tabMenu.value = { x: event.clientX, y: event.clientY, id }
}
const tabMenuItems = computed(() =>
  tabMenu.value ? menuOf('tab', { 'format.describe': { run: () => canvas.value?.describeSlide() }, 'edit.reference': { run: () => void frame.value?.referenceThing(tabMenu.value?.id ?? '') } }) : [],
)

/** Preferences ▸ Shortcuts: the slide's own mouse and keyboard conventions, which are not a single key chord. */
const SHORTCUT_NOTES = computed<[string, string][]>(() => [
  [t('Click'), t('select an object (colleagues cannot change it while you hold it)')],
  [t('Drag'), t('move it; the handles resize it')],
  [t('Double-click, Enter'), t('write in it; Enter keeps the text, Shift+Enter starts a line, Esc drops it')],
  [t('Arrows'), t('move it by 10 units; with Shift by 1')],
  [t('Ctrl + C / X / V'), t('copy, cut and paste, also from and to other programs')],
])
</script>

<template>
  <DocumentFrame
    ref="frame"
    app="creates"
    :session="session"
    :menus="menus"
    :export-formats="EXPORT_FORMATS"
    :extra-shortcuts="extraShortcuts"
    :shortcut-notes="SHORTCUT_NOTES"
    :scrapbook-host="scrapbookHost"
    @leave="(opts) => emit('leave', opts)"
    @edit-style="editStyle"
    @saved="canvas?.focus()"
  >
    <template #toolbar>
      <InsertBar
        v-if="!printing"
        data-region="toolbar"
        :shapes="state.library"
        :can-delete="state.selected !== null"
        :can-undo="state.canUndo"
        :can-redo="state.canRedo"
        :undo-label="state.undoLabel"
        :redo-label="state.redoLabel"
        :readonly="readonly"
        :present-hint="hintOf('view.present-start')"
        :present-label="t('Present')"
        @present="present('start')"
        @text="addText"
        @shape="addShape"
        @image="showImageDialog = true"
        @remove="remove"
        @undo="session.undo()"
        @redo="session.redo()"
      >
        <!-- Applying a style where composes and computes have it (owner's report, 2026-11-12): the popover only shows a
             style's look (UX-14), so without this a named style could be applied only from Format ▸ Apply style. -->
        <StylePicker :host="styleHost" :hint="hintOf('format.look')" @look="canvas?.openStyleMenu()" @styled="canvas?.focus()" />
        <StylePicker v-if="selectedKind === 'shape'" :host="labelHost" :caption="t('Label')" testid="label-picker" @look="canvas?.openStyleMenu()" @styled="canvas?.focus()" />
        <LayoutPicker ref="layoutPicker" :session="session" :readonly="readonly" :hint="hintOf('format.edit-layout')" @edit="openLayout()" @chosen="canvas?.focus()" />
      </InsertBar>
    </template>
    <PrintPreview v-if="printing" ref="preview" :source="printSource" @close="closePrint" />
    <div v-else-if="state.activeSlide" class="stage">
      <LayoutBand v-if="editing" :session="session" @done="closeLayout" />
      <div class="work">
        <SlideCanvas ref="canvas" class="canvas" data-region="document" :menu-of="menuOf" :session="session" :show-grid="gridShown" :marks="searchMarks" @styles="dialog = 'styles'" @agenda="openAgenda" @picture-box="choosePicture" />
        <LayoutPanel v-if="editing" :session="session" />
      </div>
      <LayoutOffer v-if="offer" :offer="offer" :readonly="readonly" @update="updateInstead" @name="dialog = 'name-layout'" @undo="takeOfferBack" />
      <SlideNotes v-if="notesShown && !editing" ref="notes" :session="session" :hint="hintOf('edit.slide-time')" :t="t" @present="present" />
    </div>
    <div v-else class="noslide">{{ t('This presentation has no slide.') }}</div>
    <template #overlay>
      <SearchPanel
        v-if="search.open.value"
        :ref="(panel) => (search.panel.value = panel as never)"
        :host="searchHost"
        :replace="search.replace.value"
        @close="search.closeSearch()"
        @view="search.view.value = $event"
        @help="frame?.openHelp('how-to', searchHost.helpTopic)"
      />
      <PresentShow v-if="presenting" :session="session" :from="presenting.from" view="audience" :t="t" @close="endShow" />
      <ImageImportDialog v-if="showImageDialog" :add="pictureBox ? putPicture : addPicture" @close="showImageDialog = false; pictureBox = null" @inserted="imageInserted" />
      <PromptDialog v-if="dialog === 'rename' && renaming" :title="t('Rename slide')" :label="t('Name')" :ok="t('Rename')" required :initial="renaming.name" @ok="rename" @close="dialog = null" />
      <StylesDialog v-if="dialog === 'styles'" :host="styleHost" :edit-first="styleToEdit" @close="(dialog = null), (styleToEdit = undefined)" />
      <ReferencePicker v-if="picker" :x="picker.x" :y="picker.y" :targets="(q) => session.referenceTargets(q)" @choose="putReference" @close="picker = null" />
      <ContentsDialog
        v-if="dialog === 'agenda' && agendaHost"
        :host="agendaHost"
        :title="t('Agenda')"
        :levels="false"
        :places-label="t('Slide numbers')"
        :places-note="t('after each title')"
        @close="dialog = null"
      />
      <ChangeTemplateDialog v-if="dialog === 'change-theme' || dialog === 'change-template'" :session="session" :initial="dialog === 'change-theme' ? 'theme' : 'layouts'" @close="dialog = null" />
      <SaveTemplateDialog v-if="dialog === 'save-template'" :session="session" @close="dialog = null" />
      <BuiltInLayoutDialog v-if="dialog === 'built-in-layout' && builtIn" :name="builtIn.name" @close="dialog = null" @copy="newLayout(true)" />
      <UpdateLayoutDialog v-if="dialog === 'update-preview' && updatePreview" :session="session" :preview="updatePreview" @close="previewClosed(false)" @updated="previewClosed(true)" />
      <NewLayoutDialog v-if="dialog === 'name-layout' && offer" :session="session" naming @close="dialog = null" @made="layoutMade" />
      <NewLayoutDialog v-if="dialog === 'new-layout'" :session="session" :copy-of="builtIn?.id" @close="(dialog = null), (builtIn = null)" @made="layoutMade" />
      <NumberingDialog v-if="dialog === 'numbering'" :host="numberingHost" :initial="session.selectedScheme() ?? undefined" @close="dialog = null" />
      <PromptDialog v-if="dialog === 'list-start'" :title="t('Start numbering at')" :label="t('First number')" :ok="t('Start')" required :initial="listStart()" @ok="startListAt" @close="dialog = null" />
      <ContextMenu v-if="tabMenu" :x="tabMenu.x" :y="tabMenu.y" :items="tabMenuItems" :label="t('Slide menu')" @close="tabMenu = null" />
      <PaletteDialog v-if="dialog === 'colours'" :host="styleHost" :builtin="state.palette?.builtin ?? []" @close="dialog = null" @reset="resetPalette" />
    </template>
    <template #footer>
      <!-- a thumbnail of each slide (UX-132); the tabs below are how a keyboard or a screen reader goes to one -->
      <div v-if="!printing && !editing" class="thumbs" aria-hidden="true">
        <button
          v-for="s in state.slides"
          :key="s.id"
          type="button"
          tabindex="-1"
          class="thumb"
          :class="{ on: s.id === state.activeSlide }"
          data-testid="slide-thumbnail"
          :data-slide="s.id"
          @click="session.showSlide(s.id)"
        >
          <SlideView :deck="deck" :slide="s.id" testid="thumbnail-slide" obj-class="thumb-obj" />
        </button>
      </div>
      <footer v-if="!printing" class="foot">
        <!-- while a layout is open, the tabs are the layouts; a built-in one says so in words -->
        <div v-if="editing" class="tabs" role="tablist" :aria-label="t('layouts')" data-testid="layout-strip">
          <button
            v-for="l in state.layouts"
            :key="l.id"
            type="button"
            role="tab"
            :aria-selected="l.id === editing.layout"
            :class="{ on: l.id === editing.layout }"
            @click="openLayout(l.id)"
          >
            {{ stripLabel(l) }}
          </button>
        </div>
        <div v-else class="tabs" role="tablist" :aria-label="t('slides')">
          <button
            v-for="(s, i) in state.slides"
            :key="s.id"
            type="button"
            role="tab"
            :data-thing="s.id"
            :aria-selected="s.id === state.activeSlide"
            :class="{ on: s.id === state.activeSlide }"
            :title="readonly ? undefined : t('Double-click to rename')"
            @click="session.showSlide(s.id)"
            @dblclick="askRename(s.id)"
            @keydown.delete.prevent="!readonly && session.removeSlide(s.id)"
            @contextmenu.prevent="openTabMenu($event, s.id)"
          >
            {{ session.slideLabel(s.id, i) }}<span v-if="session.secondsOf(s.id) !== null" class="time mono">{{ formatTime(session.secondsOf(s.id)!) }}</span>
          </button>
          <button v-if="!readonly" type="button" class="add" :title="t('New Slide')" :aria-label="t('new slide')" @click="session.addSlide()">+</button>
        </div>
        <div class="stats mono">
          <span v-if="here >= 0">{{ here + 1 }} / {{ state.slides.length }}</span>
          <span v-if="objectPlace" data-testid="object-place">{{ objectPlace }}</span>
          <span v-if="plan.planned" class="plan" data-testid="plan-total" :title="t('The planned times of the slides, added up')">
            {{ t('Planned {time}', { time: formatTime(plan.seconds) }) }}<template v-if="plan.unplanned"> · {{ t('{n} without a time', { n: plan.unplanned }) }}</template>
          </span>
          <span class="rev" :title="t('branch {branch}', { branch: state.branch })">{{ state.revision ?? t('empty') }}</span>
        </div>
      </footer>
    </template>
  </DocumentFrame>
</template>

<style scoped>
.stage {
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
}
.work {
  display: flex;
  flex: 1;
  min-height: 0;
  min-width: 0;
}
.canvas {
  flex: 1;
  min-width: 0;
}
.time {
  margin-inline-start: 8px;
  font-size: 11px;
  opacity: 0.7;
}
.plan {
  color: var(--ink);
}
.noslide {
  display: grid;
  place-items: center;
  color: var(--muted);
}
.thumbs {
  display: flex;
  gap: 8px;
  overflow-x: auto;
  padding: 6px 10px;
  background: var(--surface);
  border-top: 1px solid var(--line);
}
.thumb {
  flex: none;
  width: 96px;
  height: 54px;
  padding: 0;
  border: 1px solid var(--line);
  border-radius: 4px;
  background: transparent; /* the slide draws its own page */
  overflow: hidden;
}
.thumb.on {
  outline: 2px solid var(--app);
  outline-offset: 1px;
}
.foot {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  height: 36px;
  padding: 0 10px;
  background: var(--surface);
  border-top: 1px solid var(--line);
}
.tabs {
  display: flex;
  gap: 4px;
  overflow-x: auto;
}
.tabs button {
  border: 0;
  background: transparent;
  padding: 4px 14px;
  border-radius: 8px;
  white-space: nowrap;
}
.tabs button:hover {
  background: var(--mist);
  color: var(--ink); /* `--mist` stays light in dark mode */
}
.tabs button.on {
  /* `--app-soft` mixes with literal `white` (tokens.css), so it stays light regardless of theme — `--app-dark` as
   * its text is already theme-stable for the same reason as `StyleSpec.vue`'s `.marks button[aria-pressed]`; do
   * not swap to `--app-text`, which would put light-mode-only-safe light text on this still-light background. */
  background: var(--app-soft);
  color: var(--app-dark);
  font-weight: 500;
  box-shadow: inset 0 -2px 0 var(--app);
  border-radius: 8px 8px 0 0;
}
.add {
  font-size: 18px;
  line-height: 1;
  padding: 3px 11px !important;
  color: var(--muted);
}
.stats {
  display: flex;
  gap: 16px;
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
}
</style>
