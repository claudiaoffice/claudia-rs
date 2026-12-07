<script setup lang="ts">
// A text: the style bar, the page, the proposals above the panel, and the counts along the bottom, inside the
// document window every app shares (DocumentFrame).
import { pasteRefusedNotice, readClipboardText } from '~/lib/clipboard'
import { computed, nextTick, ref, watch } from 'vue'
import { countWords } from '~/lib/paragraphs'
import { cycleObject } from '~/lib/descriptions'
import { TEXT_LAYER } from '~/lib/objects'
import { placeSaid } from '~/lib/objects-list'
import { NEW_OBJECT_CAP, pictureSize, type PictureImport } from '~/lib/images'
import { pictureOf, useObjectClipboard } from '~/lib/object-clipboard'
import { NEW_OBJECT_WRAP, wrapAnnouncement, wrapLabel, wrapOf } from '~/lib/wrap'
import { toMarkdown } from '~/lib/markdown'
import { textStyleHost } from '~/lib/text-style-host'
import type { TextSession } from '~/lib/text-session'
import { hasHeadingStyles, headingsNumbered, type NumberingHost } from '~/lib/numbering'
import { looksOf, type ContentsHost } from '~/lib/contents'
import { usePageNumbers } from '~/lib/print/page-numbers'
import type { CiteMode, Show } from '~/lib/references'
import type { Thing } from '~/lib/fits/facts'
import type { ContextMenuOf, Handler, Handlers } from '~/lib/menus/assemble'
import { useMenus, windowFacts } from '~/lib/menus/use-menus'
import { referenceHandlers } from '~/lib/menus/reference-handlers'
import { notYet, frameScrapbook, windowHandlers } from '~/lib/menus/window-handlers'
import { canTurn } from '~/lib/turning'
import { searchShortcuts } from '~/lib/shortcuts'
import { useNameAndDescribe } from '~/lib/use-name-and-describe'
import { possible, tableShortcuts, type TableAction, type TableMenuHost } from '~/lib/table-menu'
import { columnPlace, mergeRect, rowPlace } from '~/lib/tables'
import { marksFor, textSearchHost } from '~/lib/text-search-host'
import { useSearch } from '~/lib/use-search'
import { stepTarget } from '~/lib/sections'
import { useI18n } from '~/lib/i18n'
import { useTheme } from '~/lib/theme'
import { remember, remembered } from '~/lib/storage'
import DocumentFrame from './DocumentFrame.vue'
import SearchPanel from './SearchPanel.vue'
import OutlinePanel from './OutlinePanel.vue'
import BibliographyPanel from './BibliographyPanel.vue'
import type { BibliographyEntry } from '~/lib/bibliography'
import PrintPreview from './PrintPreview.vue'
import ImageImportDialog from './ImageImportDialog.vue'
import { textSource } from '~/lib/print/source'
import { usePrint } from '~/lib/print/use-print'
import type { MenuItem } from './MenuBar.vue'
import { composesScrapbookHost } from '~/lib/scrapbook-composes'
import { SPELLING, actionOf, glossesAt, glassesOf, glossesToDraw, nextGloss, type GlossView } from '~/lib/glasses'
import { loadLanguageData, type LanguageData } from '~/lib/language-data'
import { NO_LANGUAGE, documentChoices, installedChoices, languageItems, type LanguageChoice, type LanguageTarget } from '~/lib/language-menu'
import { printAssets } from '~/lib/print/assets'
import GlossPopover from './GlossPopover.vue'

const props = defineProps<{ session: TextSession }>()
const emit = defineEmits<{ leave: [opts?: { startFresh?: boolean }] }>()

const session = props.session
const state = session.state
const { dark, toggle: toggleDark } = useTheme()
// `t` stays this bare (never `i18n.t`): `scripts/extract_i18n.py`'s own regex only recognises an unqualified
// `t(...)` call (`obj.t(...)` is deliberately excluded, the same way `format(...)` is) -- see its docstring.
const { t, locale, choose } = useI18n()

const frame = ref<InstanceType<typeof DocumentFrame> | null>(null)
/** composes' own dialogs; the window's (save, share, export, …) are DocumentFrame's. */
const dialog = ref<null | 'styles' | 'colours' | 'list-start' | 'numbering' | 'contents' | 'image' | 'table' | 'table-options' | 'bibliography-add' | 'bibliography-rename'>(null)
/** Fonts… ▸ Used by: the style whose editor All Styles… opens with (E3.13). */
const styleToEdit = ref<string | undefined>()
function editStyle(style: string) {
  styleToEdit.value = style
  dialog.value = 'styles'
}
const styleMenu = ref<{ x: number; y: number; mode?: 'edit' | 'apply' } | null>(null)
const styleHost = textStyleHost(session)
const active = ref<string | null>(null)
const editor = ref<{
  focus: () => void
  scrollToProposal: (id: string) => void
  scrollToParagraph: (id: string) => void
  caretPoint: () => { x: number; y: number }
  goTo: (target: string) => void
  showAt: (target: string) => boolean
  syncCaret: () => void
  glossPoint: (id: string, paragraph?: string) => { x: number; y: number } | null
} | null>(null)

// ------------------------------------------------------------------------------ her glasses (E17.6, E17.3)
// Which glasses she wears and the glosses they left: hers alone, never part of the document (D1840). Put on again on
// every (re)connection: the server forgets a window that went.
const glasses = glassesOf(session)
watch(
  () => state.status,
  (status) => {
    if (status === 'open') void glasses.load()
  },
  { immediate: true },
)
const unsentIn = (paragraph: string) => [state.sending, state.pending].some((u) => u?.at.paragraph === paragraph)
const glossViews = computed<GlossView[]>(() => glossesToDraw(state.glosses, state.paragraphs, unsentIn))
const glossOpen = ref<{ ids: string[]; x: number; y: number; keyboard: boolean } | null>(null)
const openGlosses = computed(() => (glossOpen.value ? glossViews.value.filter((g) => glossOpen.value!.ids.includes(g.id)) : []))
/** Open the gloss `at.id` names, with every other gloss at its words (D1851). */
function openGloss(at: { id: string; x: number; y: number }, keyboard = false) {
  const gloss = glossViews.value.find((g) => g.id === at.id)
  if (!gloss) return
  const here = glossesAt(glossViews.value, { paragraph: gloss.paragraph, offset: gloss.start })
  glossOpen.value = { ids: here.map((g) => g.id), x: at.x, y: at.y, keyboard }
}
/** Alt+F7 / Alt+Shift+F7 (D1851): the caret to the next or the previous gloss, and its gloss opened. */
async function goToGloss(dir: 1 | -1) {
  const order = (paragraph: string) => state.paragraphs.findIndex((p) => p.id === paragraph)
  const gloss = nextGloss(glossViews.value, session.range()?.[0] ?? null, dir, order)
  if (!gloss) return
  session.setSelection({ paragraph: gloss.paragraph, offset: gloss.start })
  editor.value?.scrollToParagraph(gloss.paragraph)
  editor.value?.focus()
  await nextTick()
  const at = editor.value?.glossPoint(gloss.id, gloss.paragraph)
  if (at) openGloss({ id: gloss.id, ...at }, true)
}
/** Take an alternative: her own edit of those words, a step in the history like her typing (D1840). */
async function takeAlternative(gloss: GlossView, words: string) {
  glossOpen.value = null
  session.setSelection({ paragraph: gloss.paragraph, offset: gloss.start }, { paragraph: gloss.paragraph, offset: gloss.end })
  await session.replaceSelection(words)
  editor.value?.focus()
}
/** Take a gloss whose remedy is a step (E17.7): "Set its language to English", one step in the history. */
async function takeGlossAction(gloss: GlossView) {
  glossOpen.value = null
  await session.takeGlossAction(gloss)
  editor.value?.focus()
}
async function dismissGloss(gloss: GlossView) {
  glossOpen.value = null
  await glasses.dismiss(gloss)
  editor.value?.focus()
}
/** The spelling gloss at the caret, for the context menu (Shift+F10 opens it with the alternatives first, D1851). */
const glossAtCaret = computed(() => {
  const at = session.range()?.[0]
  return at ? (glossesAt(glossViews.value, at).find((g) => g.glasses === SPELLING) ?? null) : null // a word's before its paragraph's
})

// What the scrapbook needs of the text (E16.7, D1108): the words selected, a place's paragraph, going there.
const scrapbookHost = composesScrapbookHost(session, {
  syncCaret: () => editor.value?.syncCaret(),
  scrollToParagraph: (id) => editor.value?.scrollToParagraph(id),
  focus: () => editor.value?.focus(),
  insertPicture: (picture, aspect) => addPicture(picture, aspect),
})

// How I look at the text is mine alone (and is remembered in this browser).
const view = ref<'flow' | 'page'>(remembered('claudia.composes.view', ['flow', 'page'], 'flow'))
const authors = ref(remembered('claudia.composes.authors', ['on', 'off'], 'off') === 'on')
watch(view, (v) => remember('claudia.composes.view', v))
watch(authors, (on) => remember('claudia.composes.authors', on ? 'on' : 'off'))

// File ▸ Print… shows the pages in place of the text (D906, D918), as in every app that prints (`lib/print/use-print.ts`).
// (A new text's language, D915, is set by the server when it creates the document: UX-33.)
const { printing, preview, open: openPrint, close: closePrint} = usePrint(session, () => editor.value?.focus())
const printSource = textSource(session)

const readonly = computed(() => session.readOnly)
/** All Styles… and Palette… open for someone who may only look too (to read them), and say why nothing in them can be
 * changed (UX-69). */
watch(dialog, (open) => {
  if ((open === 'styles' || open === 'colours') && readonly.value) session.tellLookOnly()
})
const words = computed(() => countWords(state.paragraphs))
const openProposals = computed(() => state.proposals.filter((s) => s.state === 'open').length)

// ------------------------------------------------------------------------------ doing things
/** The proposal opened where it is marked (`ProposalPopover.vue`), and where its card shows. */
const opened = ref<{ id: string; x: number; y: number } | null>(null)

function pick(id: string) {
  active.value = id
  editor.value?.scrollToProposal(id)
  // Under its mark once the scroll has settled; in the middle of the text if the mark is not on screen.
  setTimeout(() => {
    const mark = document.querySelector<HTMLElement>(`[data-testid=text] [data-proposal="${CSS.escape(id)}"]`)
    const r = mark?.getBoundingClientRect()
    opened.value = r ? { id, x: r.left, y: r.bottom + 6 } : { id, x: window.innerWidth / 3, y: window.innerHeight / 3 }
  }, 250)
}

/** The bottom bar's count, and the card's "Next": the first open proposal after `after`, in the order of the text. */
function pickNext(after?: string) {
  const open = state.proposals.filter((s) => s.state === 'open')
  const order = state.paragraphs.map((b) => b.id)
  open.sort((a, b) => order.indexOf(a.paragraph) - order.indexOf(b.paragraph) || a.start - b.start)
  const at = after ? open.findIndex((s) => s.id === after) : -1
  const next = open[(at + 1) % Math.max(open.length, 1)]
  if (next) pick(next.id)
  else closeProposal()
}
function closeProposal() {
  opened.value = null
  active.value = null
}

/** File ▸ Export… (D212, D401): Markdown is built here from `state.paragraphs`, Word and OpenDocument text by the server. The window sends what is
 * still being typed before it opens the dialog (`DocumentFrame.openDialog`), so both see the text as it stands. */
const exportFormats = [
  { value: 'md', get label() { return t('Markdown (.md)') }, mimeType: 'text/markdown', local: () => toMarkdown(state.paragraphs, Object.values(state.styles)) },
  { value: 'docx', get label() { return t('Word document (.docx)') } },
  { value: 'odt', get label() { return t('OpenDocument text (.odt)') } },
]

function openStyleMenu(at = editor.value?.caretPoint() ?? { x: 80, y: 120 }, mode: 'edit' | 'apply' = 'edit') {
  if (!state.box) editor.value?.syncCaret() // a caret in a box of a table stays there
  styleMenu.value = { ...at, mode }
}

/** Put the colours the document started with back: a real `replace_palette`, in the history like any edit.
 *
 * The set comes from the server's own `palette` answer, so there is no second copy of the nine roles to drift. */
async function resetPalette() {
  const started = state.palette?.builtin ?? []
  if (started.length && (await session.replacePalette(started))) dialog.value = null
}

function closeStyleMenu() {
  styleMenu.value = null
  editor.value?.focus()
}

// ------------------------------------------------------------------------------ Format ▸ Language (E17.7, D1858)
/** The short list of Format ▸ Language: for the document, the paragraph or the words, at the caret or the press. */
const languageMenu = ref<{ x: number; y: number; target: LanguageTarget; choices: LanguageChoice[] } | null>(null)
let languageData: Promise<LanguageData | 'failed'> | null = null
async function openLanguageMenu(target: LanguageTarget, at = editor.value?.caretPoint() ?? { x: 80, y: 120 }) {
  if (!state.box) editor.value?.syncCaret() // a caret in a box of a table stays there
  const choices =
    target === 'document'
      ? documentChoices((await printAssets()).languages, state.language ?? null, locale.value)
      : installedChoices(await (languageData ??= loadLanguageData()), locale.value)
  if (languageData && (await languageData) === 'failed') languageData = null // asked again next time
  languageMenu.value = { ...at, target, choices }
}
const languageMenuItems = computed(() => {
  const open = languageMenu.value
  if (!open) return []
  const current = { document: () => state.language ?? null, paragraph: () => session.paragraphLanguage(), words: () => session.wordsLanguage() }[open.target]()
  const choose = (tag: string | null) => {
    if (open.target === 'document') void session.setLanguage(tag)
    else if (open.target === 'paragraph') void session.setParagraphLanguage(tag)
    else void session.setWordsLanguage(tag)
  }
  return languageItems(open.target, open.choices, current, choose, t)
})
const languageMenuLabel = computed(() => ({ document: t('Language of the document'), paragraph: t('Language of this paragraph'), words: t('Language of these words') })[languageMenu.value?.target ?? 'words'])
function closeLanguageMenu() {
  languageMenu.value = null
  editor.value?.focus()
}

// composes has one way to bring text in, however it arrives (typed, "Paste", or "Paste as plain text") — there is no
// separate rich-paste path yet, so the two Edit items below are, honestly, the same operation.
/** Insert ▸ Container ▸ …: a container of the chosen type, hanging from the paragraph the caret is in (D560). */
async function addContainer(type: string) {
  const at = state.selection?.focus ?? (state.paragraphs[0] ? { paragraph: state.paragraphs[0].id, offset: 0 } : null)
  if (!at) return
  await session.addContainer(type, at, NEW_OBJECT_CAP)
}

/** Where the caret is, or the start of the text: what a new object hangs from. */
const hangFrom = () => state.selection?.focus ?? (state.paragraphs[0] ? { paragraph: state.paragraphs[0].id, offset: 0 } : null)
/** Edit ▸ Image…: a picture hangs from the character the caret is at, as a container does (E10.8, E10.16). It keeps its
 * own proportions, and is no bigger than 420 × 240 or the picture itself. The text stops above it and goes on below (D1061). */
function addPicture(picture: PictureImport, aspect: number): Promise<string | null> {
  const at = hangFrom()
  if (!at) return Promise.resolve(null)
  return session.addImage({ ...picture, fit: true }, at, pictureSize(aspect, NEW_OBJECT_CAP.h, NEW_OBJECT_CAP.w, picture.natural), NEW_OBJECT_WRAP)
}

const SHAPE_HEIGHT = 160
const TEXT_BOX = { w: 260, h: 100 }
/** Edit ▸ Text Box: an empty text box where the caret is (the same entry and key as in creates). */
async function addTextBox() {
  const at = hangFrom()
  if (at) await session.addTextBox(at, TEXT_BOX, NEW_OBJECT_WRAP)
}
/** Edit ▸ a shape of the library: it keeps its outline's proportions (a circle stays a circle). */
async function addShape(id: string) {
  const at = hangFrom()
  if (!at) return
  const aspect = (state.library.find((s) => s.id === id) ?? state.shapes[id])?.aspect ?? null
  await session.addShape(id, at, { w: Math.round(SHAPE_HEIGHT * (aspect ?? 1)), h: SHAPE_HEIGHT }, NEW_OBJECT_WRAP)
}

/** Format ▸ Wrap Text, Ctrl+Alt+R (D1064): the object selected goes on to the next way of letting the text flow round it,
 * and the status line says which one it is now, for those who cannot see the page. */
async function cycleWrap() {
  const id = state.selectedObject
  if (!id || readonly.value) return
  const now = await session.cycleWrap(id)
  if (now) session.notice(wrapAnnouncement(now), 'info')
}
/** What Wrap Text shows beside its name: the mode the selected object has now. */
const currentWrap = computed(() => (state.selectedObject && state.objects[state.selectedObject] ? wrapOf(state.objects[state.selectedObject]!.anchor).wrap : null))
function pictureInserted() {
  dialog.value = null
  nextTick(() => editor.value?.focus())
}

/** Cut, Copy and Paste of a picture (D1229): the same module as in the other two apps; a paste hangs it from the caret. */
const objectClip = useObjectClipboard({
  selected: () => {
    const id = state.selectedObject
    const o = id ? state.objects[id] : null
    return id && o ? { id, body: o, asset: o.ref ? state.images[o.ref] : undefined } : null
  },
  readonly: () => readonly.value,
  remove: (id) => session.removeObject(id),
  add: async (clip) => {
    const at = hangFrom()
    if (at) await session.addImage(pictureOf(clip), at, { w: clip.w, h: clip.h }, NEW_OBJECT_WRAP)
  },
})

async function pasteFromClipboard() {
  if (await objectClip.paste()) return
  const read = await readClipboardText()
  if ('refused' in read) return pasteRefusedNotice((text, kind) => session.notice(text, kind)) // (plain HTTP: only Ctrl+V, UX-142)
  if (read.text) {
    session.paste(read.text)
    editor.value?.focus()
  }
}

// ------------------------------------------------------------------------------ Search & replace (E9.28)
// The panel is one component for the three apps; this is the text's side of it: where it can look, how a match is named
// and gone to, and the marks the editor draws for what it found. Ctrl+F and Ctrl+H work anywhere in the window except in
// a text field of its own, which keeps the browser's find; what is selected in the text becomes the first thing to find.
const search = useSearch(() => !readonly.value, () => editor.value?.focus())
/** View ▸ Document Outline (E9.12, D1983): the floating panel of the text's sections. */
const outlineOpen = ref(false)
function closeOutline() {
  outlineOpen.value = false
  editor.value?.focus()
}
/** Tools ▸ Bibliography… (E9.15, D2181): the floating panel of the text's BibTeX entries. */
const bibliographyOpen = ref(false)
const bibliographyPanel = ref<InstanceType<typeof BibliographyPanel> | null>(null)
function closeBibliography() {
  bibliographyOpen.value = false
  editor.value?.focus()
}
/** The entry Rename… was asked for. */
const entryToRename = ref<BibliographyEntry | null>(null)
function renameEntry(entry: BibliographyEntry) {
  entryToRename.value = entry
  dialog.value = 'bibliography-rename'
}
async function renamedEntry(name: string) {
  const entry = entryToRename.value
  if (entry && (await session.renameBibliographyEntry(entry.id, name))) closeBibliographyAdd()
}
/** Add Entry… or Rename… closed: the keyboard goes back to the panel they were asked from. */
function closeBibliographyAdd() {
  dialog.value = null
  void nextTick(() => bibliographyPanel.value?.focus())
}
/** The actions of the Heading menu that act on a section. */
const SECTION_ACTIONS = ['edit.move-section-up', 'edit.move-section-down', 'format.promote-heading', 'format.demote-heading'] as const
type SectionAction = (typeof SECTION_ACTIONS)[number]
/** What the Heading menu does to the section of `heading` (E9.12, D1980, D1984), in the text and in the outline. */
function sectionHandlers(heading: string): Handlers {
  const move = (by: 1 | -1): Handler => ({
    run: () => {
      const before = stepTarget(session.sections(), heading, by)
      if (before !== undefined) void session.moveSection(heading, before)
    },
    notNow: () =>
      stepTarget(session.sections(), heading, by) !== undefined
        ? null
        : by < 0
          ? t('The section is as far up as it can go.')
          : t('The section is as far down as it can go.'),
  })
  const level = (by: 1 | -1): Handler => ({
    run: () => void session.changeHeadingLevel(heading, by),
    notNow: () => (session.levelStyleOf(heading, by) ? null : by < 0 ? t('This heading is at the top level already.') : t('There is no heading style a level deeper.')),
  })
  const handlers: Record<SectionAction, Handler> = {
    'edit.move-section-up': move(-1),
    'edit.move-section-down': move(1),
    'format.promote-heading': level(-1),
    'format.demote-heading': level(1),
  }
  return handlers
}
/** The section entries for the heading the caret is in; with the caret elsewhere they say why not. */
function caretSectionHandlers(): Handlers {
  const at = state.selection?.focus.paragraph
  if (at && session.sections().some((s) => s.heading === at)) return sectionHandlers(at)
  const off: Handler = { run: () => undefined, notNow: () => t('Put the cursor into a heading first.') }
  return Object.fromEntries(SECTION_ACTIONS.map((action) => [action, off]))
}
/** The Heading menu of a row of the outline. */
const outlineMenu = ref<{ heading: string; x: number; y: number } | null>(null)
const outlineMenuItems = computed<MenuItem[]>(() => (outlineMenu.value ? menuOf('heading', sectionHandlers(outlineMenu.value.heading)) : []))
/** While replaying, a view that follows goes to the paragraph the step touched (E5.19, D551). */
watch(
  () => state.replay?.focus,
  (focus) => {
    if (!focus || !state.replay?.follow) return
    const first = focus.find((r) => r.kind === 'text')
    if (first?.kind === 'text') editor.value?.scrollToParagraph(first.paragraph)
  },
)
const searchHost = textSearchHost({ session, goTo: (paragraph) => editor.value?.scrollToParagraph(paragraph), t })
const searchMarks = computed(() => (search.open.value ? marksFor(search.view.value.matches, search.view.value.current) : []))
const openSearch = (replace = false) => search.openSearch(replace, session.selectedText())

// ------------------------------------------------------------------------------ Name & Describe… and the keys
/** Edit ▸ Name & Describe…, Ctrl+Alt+D (D1317): the object selected, else the paragraph the caret is in. */
const nameDialog = useNameAndDescribe(session, () => editor.value?.focus())
function openDescribe() {
  if (readonly.value) return session.tellLookOnly()
  const id = state.selectedObject ?? state.selection?.focus.paragraph
  if (id) void nameDialog.open(id)
}
/** Where the caret can take a character: not while printing, not for somebody who may only look. */
const typing = () => !printing.value && !session.readOnly
// E9.32: the keys of the table entries work in a box, which is a field of its own (`whileTyping`).
const tableHost: TableMenuHost = {
  get table() {
    return session.boxTable()
  },
  get box() {
    return state.box
  },
  get readonly() {
    return readonly.value || printing.value
  },
  run: (action) => void runTable(action),
}
// The keys with rules of their own (a table's work in its boxes, which are fields); every menu entry's key comes from
// the definition (`DocumentFrame`, D1604).
const extraShortcuts = [
  ...tableShortcuts({ t }, tableHost),
  ...searchShortcuts({ find: () => openSearch(), replace: () => openSearch(true), canReplace: () => !readonly.value && !printing.value }),
]

// ------------------------------------------------------------------------------ tables (E9.32)
/** Where the menu of an object or a table is open (D1225, D1224), and a turn being tried from its Rotate By…. */
const objectMenu = ref<{ id: string; x: number; y: number } | null>(null)
const turning = ref<{ id: string; turn: number } | null>(null)
const objectMenuHost = ref<{ quarter: (direction: 1 | -1) => Promise<void>; openRotateBy: () => void } | null>(null)

/** The table whose options are open, and the column the caret was in. */
const optionsFor = ref<{ table: string; column?: string } | null>(null)

/** Insert ▸ Table…: the dialog asks how big; the table goes after the paragraph the caret is in, as it was when the
 * entry was chosen (the dialog takes the focus, and a click into its fields must not move the place). */
let tablePlace: { paragraph: string; offset: number } | null = null
function openTableDialog() {
  editor.value?.syncCaret()
  const focus = state.selection?.focus
  tablePlace = focus ? { paragraph: focus.paragraph, offset: focus.offset } : null
  dialog.value = 'table'
}
async function insertTable(size: { rows: number; cols: number; headerRows: number }) {
  dialog.value = null
  const place = tablePlace
  tablePlace = null
  if (!place) return
  const made = await session.addTable(place, size)
  if (!made) return
  await nextTick()
  document.querySelector<HTMLTextAreaElement>(`[data-object="${CSS.escape(made.object)}"] textarea`)?.focus()
}
function openTableOptions(table: string, column?: string) {
  optionsFor.value = { table, column }
  dialog.value = 'table-options'
}

/** What the table entries of Edit do, to the table and the box the caret is in. */
async function runTable(action: TableAction) {
  const table = session.boxTable()
  const box = state.box
  if (!table || !box || !possible(tableHost, action)) return
  switch (action) {
    case 'row-above':
    case 'row-below':
      await session.insertRows(table.id, rowPlace(box.row, action === 'row-above' ? 'above' : 'below'))
      break
    case 'row-delete':
      await session.deleteRows(table.id, [box.row])
      break
    case 'column-left':
    case 'column-right':
      await session.insertColumns(table.id, columnPlace(box.col, action === 'column-left' ? 'left' : 'right'))
      break
    case 'column-delete':
      await session.deleteColumns(table.id, [box.col])
      break
    case 'sort-ascending':
    case 'sort-descending':
      await session.sortRows(table.id, box.col, action === 'sort-descending')
      break
    case 'merge-cells': {
      const joined = mergeRect(table, box)
      if (joined) await session.mergeCells(table.id, joined.row, joined.col, joined.rows, joined.cols)
      break
    }
    case 'split-cell':
      await session.splitCell(table.id, box.row, box.col)
      break
    case 'options':
      openTableOptions(table.id, box.col)
      break
  }
}

function makeList(scheme: 'bullets' | 'numbers') {
  void session.makeList(scheme)
  editor.value?.focus()
}

/** The kind of list the caret is in, if it is one of the two the menu names. */
const currentKind = () => (['bullets', 'numbers'] as const).find((kind) => kind === session.currentScheme()) ?? null

function startListAt(value: string) {
  const start = Number.parseInt(value, 10)
  if (Number.isInteger(start) && start >= 1 && start <= 999999) {
    void session.startAt(start)
    dialog.value = null
    editor.value?.focus()
  }
}
const listStart = () => String(state.lists.find((l) => l.id === session.currentItem()?.list)?.start ?? 1)

/** What the numbering manager works with (E9.22): the text's books, and the session's requests. */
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
/** Insert ▸ Cross-Reference…: the picker at the caret. */
const picker = ref<{ x: number; y: number } | null>(null)
function openPicker() {
  picker.value = editor.value?.caretPoint() ?? { x: 200, y: 200 }
}
/** Insert ▸ Citation…: its picker at the caret (E9.16). */
const citePicker = ref<{ x: number; y: number } | null>(null)
function openCitePicker() {
  citePicker.value = editor.value?.caretPoint() ?? { x: 200, y: 200 }
}
async function putCitation(entry: string, mode: CiteMode) {
  citePicker.value = null
  await session.insertCitation([entry], mode)
  editor.value?.focus()
}
async function putReference(target: string, show: Show) {
  picker.value = null
  await session.insertReference(target, show)
  editor.value?.focus()
}
/** The reference at the caret: the one right after it, else the one right before it (or the selected one). */
function referenceAtCaret() {
  const sel = state.selection
  if (!sel) return null
  const at = sel.anchor.paragraph === sel.focus.paragraph ? Math.min(sel.anchor.offset, sel.focus.offset) : sel.focus.offset
  return session.referenceAt({ paragraph: sel.focus.paragraph, offset: at }) ?? (at > 0 ? session.referenceAt({ paragraph: sel.focus.paragraph, offset: at - 1 }) : null)
}
function goToTarget() {
  const found = referenceAtCaret()
  if (found && found.shown?.state !== 'broken') editor.value?.goTo(found.field.target)
}
/** A reference's own menu (mock-up C, D1607, UX-99): Show As ▸ its ways, Go to Target and Remove Reference. */
const refMenu = ref<{ paragraph: string; index: number; x: number; y: number } | null>(null)
const refMenuItems = computed<MenuItem[]>(() => {
  const at = refMenu.value
  const paragraph = at && state.paragraphs.find((b) => b.id === at.paragraph)
  const field = paragraph?.fields?.[at!.index]
  if (!at || !paragraph || field?.kind !== 'ref') return [] // a citation has no menu of its own yet (E9.16)
  const broken = paragraph.shown?.[at.index]?.state === 'broken'
  return menuOf('reference', {
    ...referenceHandlers(t, { show: field.show, setShow: (s) => void session.setFieldShow(at.paragraph, at.index, s), remove: () => void session.replaceSelection('') }),
    'edit.go-to-target': { run: () => editor.value?.goTo(field.target), notNow: () => (broken ? t('What this reference pointed at is gone.') : null) },
  })
})

/** In Page view, the page each paragraph starts on, for the tables of contents (E9.31, step F). */
const pageNumbers = usePageNumbers(session, () => view.value === 'page' && !printing.value)

/** The table of contents whose options are open (E9.31), and what the dialog works with. */
const contentsOf = ref<string | null>(null)
const contentsHost = computed<ContentsHost | null>(() => {
  const paragraph = state.paragraphs.find((b) => b.id === contentsOf.value)
  if (!paragraph?.generated) return null
  return {
    paragraph: paragraph.id,
    options: paragraph.generated,
    entries: paragraph.entries ?? [],
    looks: looksOf(paragraph.entries ?? [], Object.values(state.styles)),
    readOnly: readonly.value,
    set: (options) => session.setContents(paragraph.id, options),
    remove: () => session.removeContents(paragraph.id),
  }
})
function openContents(paragraph: string) {
  contentsOf.value = paragraph
  dialog.value = 'contents'
}
/** Insert ▸ Table of Contents: one at the caret; with the caret on a table, its options (the mock-up's rule). */
function insertContents() {
  const on = session.currentContents()
  if (on) openContents(on.id)
  else void session.insertContents().then(() => editor.value?.focus())
}

// ------------------------------------------------------------------------------ menus (D1644)
// The menus and context menus are the definition's (`menus.generated.ts`); what is true now says what fits (`fits/`),
// and these handlers say what each entry does here.
function ask(text: string) {
  frame.value?.ask(text)
}

/** What is selected, for what fits (D1601): the boxes of a table the caret is in, an object, or the text at the caret. */
/** Edit ▸ Select Next / Previous Object (D1740, D1743): the text's one stack, front first; an object behind the text is
 * reached too. Wraps round; the object is brought into view and takes the keys. */
async function stepObject(step: 1 | -1) {
  const id = cycleObject([...(state.order[TEXT_LAYER] ?? [])], state.selectedObject, step)
  if (!id) return
  await session.selectObject(id, state.objects[id]?.anchor.holder)
  await nextTick()
  const el = document.querySelector<HTMLElement>(`[data-object="${CSS.escape(id)}"]`)
  el?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  el?.focus({ preventScroll: true })
}
/** Where the one selected object lies in the text's stack, for the status line (D1740). */
const objectPlace = computed(() => placeSaid(t, state.selectedObject ? session.stackPlace(state.selectedObject) : null))

function selectionNow(): Thing[] {
  if (state.box) return [{ kind: 'table-cells', count: possible(tableHost, 'merge-cells') ? 2 : 1, merged: possible(tableHost, 'split-cell') }]
  const o = state.selectedObject ? state.objects[state.selectedObject] : undefined
  if (o) return [{ kind: 'object', holdsText: o.kind !== 'image' && o.kind !== 'chart' && o.kind !== 'table', canTurn: canTurn(o.kind), onGrid: false }]
  const sel = state.selection
  if (!sel) return []
  const range = sel.anchor.paragraph !== sel.focus.paragraph || sel.anchor.offset !== sel.focus.offset
  return [{ kind: 'text', range, listItem: !!session.currentItem() }]
}
/** A table's own entry: on the box the caret is in, and only where it has something to do (`possible`). */
const table = (action: TableAction): Handler => ({
  run: () => void runTable(action),
  notNow: () => (possible(tableHost, action) ? null : state.box ? t('That cannot be done in this table.') : t('Put the cursor into a box of the table first.')),
})
const shape = (id: string): Handler => ({
  run: () => void addShape(id),
  notNow: () => (state.library.some((s) => s.id === id) ? null : t('This server offers no such shape.')),
})
const styles = () => Object.values(state.styles)
/** The words of a table's boxes have no language of their own yet (E17.7): the document's is theirs. */
function noLanguageHere(): string | null {
  return state.box ? t('The words in a table take the language of the document.') : atCaret()
}
/** What hangs from the caret, or goes in at it, needs a caret. */
function atCaret(): string | null {
  return state.selection ? null : t('Put the cursor into a text first.')
}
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
    ask,
    help: (mode) => frame.value?.openHelp(mode),
    language: { current: () => locale.value, choose },
  }),
  'format.describe': { run: () => openDescribe() },
  // the paragraph with the caret (D554), or the object selected
  'edit.reference': { run: () => void frame.value?.referenceThing(state.selectedObject ?? state.selection?.focus.paragraph ?? '') },
  'edit.go-to-target': { run: () => goToTarget(), notNow: () => (referenceAtCaret() ? null : t('There is no reference here.')) },
  ...referenceHandlers(t, null),
  'edit.edit-text': { run: () => void (state.selectedObject && (state.editingObject = state.selectedObject)) },
  'edit.select-next-object': { run: () => void stepObject(1) },
  'edit.select-previous-object': { run: () => void stepObject(-1) },
  'edit.delete': { run: () => void (state.selectedObject && session.removeObject(state.selectedObject)) },
  // where a word may never break (D912, as in Word and LibreOffice): a key without an entry ("Keys without entry")
  'edit.nonbreaking-hyphen': { run: () => session.type('‑'), notNow: () => (typing() ? atCaret() : t('Put the cursor into a text first.')) },
  'insert.contents': { run: () => insertContents(), notNow: atCaret },
  'insert.cross-reference': { run: () => openPicker(), notNow: atCaret },
  'insert.citation': { run: () => openCitePicker(), notNow: atCaret },
  'insert.table': { run: () => openTableDialog(), notNow: () => (state.box ? t('A table cannot go into a table.') : atCaret()) },
  // a picture, a text box and a shape hang from the caret's character, like a container (E10.16)
  'edit.image': { run: () => (dialog.value = 'image'), notNow: atCaret },
  'edit.text-box': { run: () => void addTextBox(), notNow: atCaret },
  'insert.shape.circle': shape('circle'),
  'insert.shape.rectangle': shape('rectangle'),
  'insert.shape.triangle': shape('triangle'),
  ...Object.fromEntries(['latex', 'mermaid', 'typst'].map((type) => [`insert.container.${type}`, { run: () => void addContainer(type) }])),
  'format.apply-style': { run: () => openStyleMenu(undefined, 'apply') },
  'format.look': { run: () => openStyleMenu() },
  'format.all-styles': { run: () => (dialog.value = 'styles') },
  'format.rotate-by': { run: () => objectMenuHost.value?.openRotateBy() },
  // the object's own (D1064): the key and a native shell go on to the next mode
  'format.wrap-text': {
    run: () => void cycleWrap(),
    label: () => (currentWrap.value ? t('Wrap Text: {mode}', { mode: wrapLabel(currentWrap.value) }) : t('Wrap Text…')),
  },
  'format.bulleted-list': { run: () => makeList('bullets'), checked: () => currentKind() === 'bullets' },
  'format.numbered-list': { run: () => makeList('numbers'), checked: () => currentKind() === 'numbers' },
  'format.list-continue': { run: () => void session.continueList(), notNow: () => (session.canContinue() ? null : t('There is no list before this one to go on from.')) },
  'format.list-start': { run: () => (dialog.value = 'list-start') },
  'format.list-indent': { run: () => void session.indent(1) },
  'format.list-outdent': { run: () => void session.indent(-1) },
  'format.number-headings': {
    run: () => void session.numberHeadings(!headingsNumbered(styles())),
    checked: () => headingsNumbered(styles()),
    notNow: () => (hasHeadingStyles(styles()) ? null : t('No style gives a heading level here.')),
  },
  'format.all-numbering': { run: () => (dialog.value = 'numbering') },
  'format.colours': { run: () => (dialog.value = 'colours') },
  'format.language.document': { run: () => void openLanguageMenu('document') },
  'format.language.paragraph': { run: () => void openLanguageMenu('paragraph'), notNow: noLanguageHere },
  'format.language.words': { run: () => void openLanguageMenu('words'), notNow: noLanguageHere },
  'format.language.none': { run: () => void session.setWordsLanguage(NO_LANGUAGE), notNow: noLanguageHere },
  'view.authors': { run: () => (authors.value = !authors.value), checked: () => authors.value },
  ...caretSectionHandlers(),
  'view.outline': { run: () => (outlineOpen.value ? closeOutline() : (outlineOpen.value = true)), checked: () => outlineOpen.value },
  'tools.bibliography': { run: () => (bibliographyOpen.value ? bibliographyPanel.value?.focus() : (bibliographyOpen.value = true)) },
  // View ▸ Writing (E17.6, D1851): her glasses, on and off, and from gloss to gloss
  'view.writing.spelling': { run: () => void glasses.toggle(SPELLING), checked: () => glasses.wearing(SPELLING) },
  'view.writing.next-gloss': { run: () => void goToGloss(1), notNow: () => (glossViews.value.length ? null : t('Your glasses have left no glosses here.')) },
  'view.writing.previous-gloss': { run: () => void goToGloss(-1), notNow: () => (glossViews.value.length ? null : t('Your glasses have left no glosses here.')) },
  // one switch (D1611): ticked is pages, not ticked flowing text
  'view.page': { run: () => (view.value = view.value === 'page' ? 'flow' : 'page'), checked: () => view.value === 'page' },
  // a table's own (its context menu, D1224): on the box the caret is in
  'tools.table-options': table('options'),
  'tools.merge-cells': table('merge-cells'),
  'tools.split-cell': table('split-cell'),
  'tools.sort-ascending': table('sort-ascending'),
  'tools.sort-descending': table('sort-descending'),
  'edit.row-insert-above': table('row-above'),
  'edit.row-insert-below': table('row-below'),
  'edit.row-delete': table('row-delete'),
  'edit.column-insert-left': table('column-left'),
  'edit.column-insert-right': table('column-right'),
  'edit.column-delete': table('column-delete'),
  'edit.row-height': notYet(t),
  'edit.column-width': notYet(t),
}))

const menus = useMenus('composes', {
  handlers: () => handlers.value,
  // the picker asks the server what can be referred to: the page does not know before
  facts: () => windowFacts(state, { selection: selectionNow(), objectsHere: (state.order[TEXT_LAYER] ?? []).length, references: true, desktop: frame.value?.inDesktopApp(), previewing: printing.value }),
  notice: (why) => session.notice(why, 'info'),
})
/** A context menu of this window: what fits the thing pressed, by the definition. */
const menuOf: ContextMenuOf = (id, own) => menus.value.context(id, own)

/** A right press on the words (D1603): the paragraph's menu, a heading's or a list's where the caret is in one. */
const textMenu = ref<{ x: number; y: number; gloss?: string } | null>(null)
const textMenuItems = computed<MenuItem[]>(() => {
  const at = textMenu.value
  if (!at) return []
  const style = state.styles[session.currentStyle() ?? '']
  const kind = session.currentItem() ? 'list' : style?.heading !== null && style?.heading !== undefined ? 'heading' : 'paragraph'
  const own = menuOf(kind, { 'format.apply-style': { run: () => openStyleMenu(at, 'apply') }, 'format.language.words': { run: () => void openLanguageMenu('words', at), notNow: noLanguageHere } })
  const gloss = glossOfMenu.value
  if (!gloss) return own
  // a glossed word: its alternatives first, then Dismiss here, then the paragraph's own entries (D1851)
  const found = glasses.state.alternatives[gloss.id]
  const words = Array.isArray(found) ? found : []
  const choices: MenuItem[] = state.me.role === 'viewer' ? [] : words.map((word) => ({ label: word, action: () => void takeAlternative(gloss, word) }))
  const step = state.me.role === 'viewer' ? null : actionOf(gloss, t, locale.value)
  if (step) choices.push({ label: step, action: () => void takeGlossAction(gloss) })
  if (found === 'loading') choices.push({ label: t('Looking for alternatives…'), disabled: true })
  return [...choices, { label: t('Dismiss here'), action: () => void dismissGloss(gloss) }, { label: '', separator: true }, ...own]
})
/** The gloss a text menu is about: the word the pointer pressed, or the one at the caret (Shift+F10, the menu key). */
const glossOfMenu = computed(() => {
  const pressed = textMenu.value?.gloss
  return pressed ? (glossViews.value.find((g) => g.id === pressed) ?? null) : glossAtCaret.value
})
watch(textMenu, (open) => {
  const gloss = glossOfMenu.value
  if (open && gloss && state.me.role !== 'viewer') void glasses.alternatives(gloss)
})

// Preferences ▸ Shortcuts (D122/D126): the things that are not a `keydown` shortcut at all — typing itself, and native
// Ctrl+C/X/V, which the browser already handles for whatever has focus.
const SHORTCUT_NOTES = computed<[string, string][]>(() => [
  [t('Type'), t('write; a word is sent when it ends, and the others see where you are')],
  [t('Enter'), t('end the paragraph (after a heading the next one is body text); in a list, the next item; on an empty item, out of the list')],
  [t('Tab / Shift + Tab'), t('in a list, one level in or out')],
  [t('Backspace / Delete'), t('delete; at the edge of a paragraph it joins the one next to it')],
  [t('Ctrl + Backspace / Delete'), t('delete a word')],
  [t('Ctrl + C / X / V'), t('copy, cut and paste, also from and to other programs')],
  [t('@ai review this text'), t('the ai proposes changes; you accept or reject each')],
])
</script>

<template>
  <DocumentFrame
    ref="frame"
    app="composes"
    data-testid="text-workspace"
    :session="session"
    :menus="menus"
    :export-formats="exportFormats"
    :extra-shortcuts="extraShortcuts"
    :shortcut-notes="SHORTCUT_NOTES"
    :scrapbook-host="scrapbookHost"
    @leave="(opts) => emit('leave', opts)"
    @edit-style="editStyle"
  >
    <template #toolbar>
      <StyleBar v-if="!printing" data-region="toolbar" :session="session" :view="view" :authors="authors" @view="view = $event" @authors="authors = $event" @styled="editor?.focus()" @look="openStyleMenu" />
    </template>
    <PrintPreview v-if="printing" ref="preview" :source="printSource" @close="closePrint" />
    <TextEditor v-else ref="editor" data-region="document" :session="session" :view="view" :authors="authors" :active="active" :marks="searchMarks" :glosses="glossViews" :pages="pageNumbers" :turning="turning" @gloss="openGloss($event)" @proposal="pick" @style-menu="textMenu = $event" @contents="openContents" @reference-menu="refMenu = $event" @table-options="openTableOptions" @object-menu="objectMenu = $event" />
    <template #footer>
      <footer v-if="!printing" class="foot">
        <div class="stats mono" aria-live="polite">
          <span><b data-testid="words">{{ words }}</b> {{ words === 1 ? t('word') : t('words') }}</span>
          <span><b>{{ state.paragraphs.length }}</b> {{ state.paragraphs.length === 1 ? t('paragraph') : t('paragraphs') }}</span>
          <span v-if="objectPlace" data-testid="object-place">{{ objectPlace }}</span>
          <button v-if="openProposals" type="button" class="proposals" data-testid="open-proposals" :title="t('Open the first proposal')" @click="pickNext()"><b>{{ openProposals }}</b> {{ openProposals === 1 ? t('proposal') : t('proposals') }}</button>
        </div>
        <span class="rev mono" :title="t('branch {branch}', { branch: state.branch })">{{ state.revision ?? t('empty') }}</span>
      </footer>
    </template>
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
      <BibliographyPanel v-if="bibliographyOpen && !printing" ref="bibliographyPanel" :session="session" @close="closeBibliography" @add="dialog = 'bibliography-add'" @rename="renameEntry" />
      <OutlinePanel v-if="outlineOpen && !printing" :session="session" @close="closeOutline" @show="editor?.showAt($event)" @go="editor?.goTo($event)" @menu="outlineMenu = $event" />
      <ContextMenu v-if="outlineMenu" :x="outlineMenu.x" :y="outlineMenu.y" :items="outlineMenuItems" :label="t('Heading menu')" @close="outlineMenu = null" />
      <ProposalPopover v-if="opened" :id="opened.id" :key="opened.id" :session="session" :x="opened.x" :y="opened.y" @close="closeProposal" @next="pickNext(opened.id)" />
      <StyleMenu v-if="styleMenu" :host="styleHost" :x="styleMenu.x" :y="styleMenu.y" :mode="styleMenu.mode" @close="closeStyleMenu" @styles="(styleMenu = null), (dialog = 'styles')" />
      <ImageImportDialog v-if="dialog === 'image'" :add="addPicture" @close="dialog = null" @inserted="pictureInserted" />
      <StylesDialog v-if="dialog === 'styles'" :host="styleHost" :edit-first="styleToEdit" @close="(dialog = null), (styleToEdit = undefined)" />
      <ReferencePicker v-if="picker" :x="picker.x" :y="picker.y" :targets="(q) => session.referenceTargets(q)" @choose="putReference" @close="(picker = null), editor?.focus()" />
      <CitationPicker v-if="citePicker" :x="citePicker.x" :y="citePicker.y" :entries="state.bibliography" @choose="putCitation" @close="(citePicker = null), editor?.focus()" />
      <NameAndDescribeDialog v-if="nameDialog.details.value" :details="nameDialog.details.value" @save="nameDialog.save" @close="nameDialog.close" />
      <TextObjectMenu ref="objectMenuHost" :session="session" :menu="objectMenu" :menu-of="menuOf" :clipboard="objectClip" @close="objectMenu = null" @turning="turning = $event" @styles="dialog = 'styles'" />
      <ContextMenu v-if="languageMenu" :x="languageMenu.x" :y="languageMenu.y" :items="languageMenuItems" :width="220" :label="languageMenuLabel" @close="closeLanguageMenu" />
      <ContextMenu v-if="textMenu" :x="textMenu.x" :y="textMenu.y" :items="textMenuItems" :label="t('Paragraph menu')" @close="textMenu = null" />
      <GlossPopover v-if="glossOpen && openGlosses.length" :key="glossOpen.ids.join()" :glosses="openGlosses" :x="glossOpen.x" :y="glossOpen.y" :store="glasses" :can-take="state.me.role !== 'viewer'" :keyboard="glossOpen.keyboard" @take="takeAlternative" @act="takeGlossAction" @dismiss="dismissGloss" @close="glossOpen = null" />
      <ContextMenu v-if="refMenu && refMenuItems.length" :x="refMenu.x" :y="refMenu.y" :items="refMenuItems" :width="260" :label="t('Reference menu')" @close="refMenu = null" />
      <ContentsDialog v-if="dialog === 'contents' && contentsHost" :host="contentsHost" :title="t('Table of contents')" @close="dialog = null" />
      <NumberingDialog v-if="dialog === 'numbering'" :host="numberingHost" :initial="session.currentScheme() ?? undefined" @close="dialog = null" />
      <AddBibliographyEntryDialog v-if="dialog === 'bibliography-add'" :session="session" @close="closeBibliographyAdd" />
      <PromptDialog v-if="dialog === 'bibliography-rename' && entryToRename" :title="t('Rename bibliography entry')" :label="t('Name (leave it empty for the one worked out from the entry)')" :ok="t('Rename')" :initial="entryToRename.named ? entryToRename.name : ''" :placeholder="entryToRename.named ? '' : entryToRename.name" @ok="renamedEntry" @close="closeBibliographyAdd" />
      <PromptDialog v-if="dialog === 'list-start'" :title="t('Start numbering at')" :label="t('First number')" :ok="t('Start')" required :initial="listStart()" @ok="startListAt" @close="dialog = null" />
      <TableDialog v-if="dialog === 'table'" @insert="insertTable" @close="dialog = null" />
      <TableOptionsDialog v-if="dialog === 'table-options' && optionsFor" :session="session" :table="optionsFor.table" :start-column="optionsFor.column" @close="(dialog = null), (optionsFor = null)" />
      <PaletteDialog v-if="dialog === 'colours'" :host="styleHost" :builtin="state.palette?.builtin ?? []" @close="dialog = null" @reset="resetPalette" />
    </template>
  </DocumentFrame>
</template>

<style scoped>
.proposals {
  border: 0;
  padding: 0;
  background: none;
  font: inherit;
  color: inherit;
  cursor: pointer;
  text-decoration: underline dotted;
  text-underline-offset: 3px;
}
.foot {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  height: 32px;
  padding: 0 14px;
  background: var(--surface);
  border-top: 1px solid var(--line);
  font-size: 12px;
  color: var(--muted);
}
.stats {
  display: flex;
  gap: 16px;
}
.stats b {
  color: var(--text);
  font-weight: 500;
}
</style>
