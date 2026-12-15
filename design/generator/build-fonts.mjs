// Builds claudia-fonts.penpot: every font design of Claudia (E3.13, E3.3) in one file of its own.
//
//   node build-fonts.mjs out/claudia-fonts.penpot      (needs the web app at CLAUDIA_URL for measuring text)
//
// The screens that were built are made of the tokens and of components, like claudia.penpot; the mock-ups and the
// architecture pictures are their SVGs brought in as layers (src/svg-import.mjs); the screenshots of slice f are
// pictures. Every design says what it is: its status, its decisions, the file it comes from.
import * as penpot from '@penpot/library'
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'
import { buildTokens, extendScale, TYPE, fontSpecOf } from './src/tokens.mjs'
import { createMeasurer } from './src/measure.mjs'
import { configure, emit, layout, parseColorText, rect } from './src/model.mjs'
import { buildLibrary } from './src/library.mjs'
import { buildDialogLibrary } from './src/dialogs.mjs'
import { svgBoard } from './src/svg-import.mjs'
import { FONT_TYPE, addFontDialog, addFontsDialog, buildFontsLibrary, buildStatusLabel, fontNotice, fontsDialog, labelled, moveDialog, overview, replaceDialog, serverSettingsFonts } from './src/fonts.mjs'

const REPO = process.env.CLAUDIA_REPO ?? '/home/claude/claudia'
const MOCKS = `${REPO}/claudiaoffice-log/notes/mockups`
const OUT = process.argv[2] ?? 'out/claudia-fonts.penpot'
const URL_ = process.env.CLAUDIA_URL ?? 'http://127.0.0.1:8765/'

extendScale({ type: FONT_TYPE })
const measurer = await createMeasurer({ url: URL_, cacheFile: 'out/measure-cache.json' })
mkdirSync('out', { recursive: true })

const normal = new Map()
for (const [name, t] of Object.entries(TYPE)) if (t.lh === 'normal') normal.set(t, await measurer.lineHeight({ ...fontSpecOf(name), lh: 'normal' }))
const T = buildTokens({ cssFile: `${REPO}/web/app/assets/tokens.css`, lineHeightOf: (t) => normal.get(t) })
const tokens = T.resolver()
const ctx = configure({ tokens, measurer, fileKey: 'claudia-fonts', fileId: null })

// --- the parts ---
const lib = buildLibrary()
const d = buildDialogLibrary(lib)
const f = buildFontsLibrary(lib, d, tokens)
const statusSet = buildStatusLabel(tokens)

// --- the designs, with what each one is ---
const PAGES = {
  docs: 'Fonts in the document (built)',
  add: 'Add font & Add to server (built)',
  settings: 'Server settings ▸ Fonts (built)',
  get: 'Get from a font source (agreed)',
  earlier: 'Earlier explorations',
  arch: 'Architecture',
}
const mock = (name) => `claudiaoffice-log/notes/mockups/${name}`
const web = (name) => `web/app/components/${name}`

/** Pictures (PNG) go into the file as media, drawn as the fill of a rectangle of their own size. */
const media = []
function picture(file, name) {
  const bytes = readFileSync(file)
  if (bytes.toString('ascii', 1, 4) !== 'PNG') throw new Error(`${file} is not a PNG`)
  const width = bytes.readUInt32BE(16)
  const height = bytes.readUInt32BE(20)
  const shape = rect(name, { w: width, h: height, fill: { image: null } })
  media.push({ shape, bytes, width, height, name })
  return shape
}

const items = [
  // Fonts in the document: slice i (D1051–D1055), built on g, h and j
  { page: PAGES.docs, title: 'The notice on opening', status: 'built', decisions: 'D1051 (replaces the font banner of D1306); D1042 (the five words)', source: web('FontNotice.vue'), note: 'Under the menu bar of composes, computes and creates, only when a page may break differently (a missing font or another version); Fonts… opens the dialog below, Dismiss hides it for this person and document.', design: () => fontNotice(f) },
  { page: PAGES.docs, title: 'Format ▸ Style ▸ Fonts… (editor or owner)', status: 'built', decisions: 'D1042, D1052, D1053, D1054, D1055, D1060; D306, D151', source: web('FontsDialog.vue'), note: 'Ctrl+Shift+F in all three apps and desktop clients. Used by is open in full for Inter (▾/▴). Buttons per status: Replace… and Add font… (missing), Add font… (stand-in), Use this version (other version), Add to server… (kept).', design: () => fontsDialog(lib, d, f) },
  { page: PAGES.docs, title: 'Format ▸ Style ▸ Fonts… (viewer)', status: 'built', decisions: 'D1042, D1055', source: web('FontsDialog.vue'), note: 'Anyone who can open the document sees the list; a viewer gets no button rather than a greyed one.', design: () => fontsDialog(lib, d, f, { editor: false }) },
  { page: PAGES.docs, title: 'Replace Segoe UI with…', status: 'built', decisions: 'D1052', source: web('ReplaceFontDialog.vue'), note: 'The fonts of the document’s server and those kept in the document; a name that is not here may be typed. One undoable step.', design: () => replaceDialog(lib, d, f) },
  { page: PAGES.docs, title: 'Mock-up: Fonts in this document (board 3, revised 2026-11-30)', status: 'built', decisions: 'D1042–D1055', source: mock('fonts-3-fonts-in-this-document.svg'), note: 'The agreed design the dialog was built from. Built differently: Other version says “another file here than the one it was written with” (a pin records no version numbers); the sentence names the styles that set the font.', design: () => svgBoard(`${MOCKS}/fonts-3-fonts-in-this-document.svg`, 'fonts-3-fonts-in-this-document', measurer) },
  { page: PAGES.docs, title: 'Mock-up: the notice on opening, Replace…, Used by in full (board 10)', status: 'built', decisions: 'D1051, D1052, D1055', source: mock('fonts-10-replace-and-notice.svg'), design: () => svgBoard(`${MOCKS}/fonts-10-replace-and-notice.svg`, 'fonts-10-replace-and-notice', measurer) },
  // Add font… and Add to server…: slice k (D1056–D1059)
  { page: PAGES.add, title: 'Add a font for Segoe UI (Add font…)', status: 'built', decisions: 'D1056, D1057, D1048, D1059, D1060; D151, D153', source: `${web('AddFontDialog.vue')}, ${web('AdminSignIn.vue')}`, note: 'Check first, nothing changes before Add font. A CFF file is accepted with a note; a refusal says why in words. Add to <server> asks for the administrator’s sign-in when this tab has none; the server decides.', design: () => addFontDialog(lib, d, f) },
  { page: PAGES.add, title: 'Add Source Serif 4 to Studio server? (Add to server…)', status: 'built', decisions: 'D1058, D1059, D1057', source: web('MoveFontDialog.vue'), note: 'On a kept font: the document’s file moves to the server as This server, with the licence in words; the document stops keeping it.', design: () => moveDialog(lib, d) },
  { page: PAGES.add, title: 'Mock-up: Add font… and Add to server… (board 9)', status: 'built', decisions: 'D1056–D1059', source: mock('fonts-9-add-font.svg'), note: 'Brought in line with the product on 2026-12-01 (“✓ may be kept”, the CFF note, the refusal words). Its annotation 4 is the owner’s open question.', design: () => svgBoard(`${MOCKS}/fonts-9-add-font.svg`, 'fonts-9-add-font', measurer) },
  // Server settings ▸ Fonts: slice f (D1041)
  { page: PAGES.settings, title: 'Server settings ▸ Fonts', status: 'built', decisions: 'D1041, D94, D905, D911, D153, D168', source: `${web('AdminShell.vue')}, ${web('AdminFonts.vue')}`, note: 'Collections, families with what each stands in for, and every file that is not used with its reason in words. Rebuilt from the screenshot of slice f below; the families table is shortened to six rows.', design: () => serverSettingsFonts(lib, d, f, tokens) },
  { page: PAGES.settings, title: 'Add fonts to anna’s server: the check step', status: 'built', decisions: 'D1041, D94', source: web('AddFontsDialog.vue'), note: 'Nothing on the server changes until Add is pressed; a file that cannot be used is left out with its reason.', design: () => addFontsDialog(lib, d, f, tokens) },
  { page: PAGES.settings, title: 'Screenshot: Server settings ▸ Fonts as built', status: 'screenshot', decisions: 'D1041', source: mock('fonts-built-1-page.png'), note: 'Slice f, 2026-11-16. A picture: not editable.', design: () => picture(`${MOCKS}/fonts-built-1-page.png`, 'fonts-built-1-page') },
  { page: PAGES.settings, title: 'Screenshot: Add fonts…, the check', status: 'screenshot', decisions: 'D1041, D94', source: mock('fonts-built-2-check.png'), note: 'A picture: not editable.', design: () => picture(`${MOCKS}/fonts-built-2-check.png`, 'fonts-built-2-check') },
  { page: PAGES.settings, title: 'Screenshot: a file that is not usable', status: 'screenshot', decisions: 'D1041', source: mock('fonts-built-3-not-usable.png'), note: 'A picture: not editable.', design: () => picture(`${MOCKS}/fonts-built-3-not-usable.png`, 'fonts-built-3-not-usable') },
  { page: PAGES.settings, title: 'Mock-up: Server settings ▸ Fonts (board 1)', status: 'built', decisions: 'D1041 (three answers instead of D94’s yes/no), D430', source: mock('fonts-1-server-settings.svg'), note: 'Built as slice f with the owner’s answers; the fetch of open collections and Edit stand-ins… are backlog (f2).', design: () => svgBoard(`${MOCKS}/fonts-1-server-settings.svg`, 'fonts-1-server-settings', measurer) },
  { page: PAGES.settings, title: 'Mock-up: Add fonts…, check first, then add (board 2)', status: 'built', decisions: 'D1041, D94', source: mock('fonts-2-add-fonts.svg'), design: () => svgBoard(`${MOCKS}/fonts-2-add-fonts.svg`, 'fonts-2-add-fonts', measurer) },
  // earlier explorations
  { page: PAGES.get, title: 'Mock-up: Get open fonts from font sources (board 11)', status: 'agreed', decisions: 'D1800–D1806', source: mock('fonts-11-get-from-a-font-source.svg'), note: 'E3.13 slice d, agreed 2026-12-01. A: Get and Get all N in Fonts…; B: while getting and after; C: failures in words; D: the history lines; E: Server settings ▸ Fonts with the switch, the space line, a got font collection and Remove collection… that deletes for real. The board says Get on the row and puts the source under Laid out with (the owner agreed the board as drawn).', design: () => svgBoard(`${MOCKS}/fonts-11-get-from-a-font-source.svg`, 'fonts-11-get-from-a-font-source', measurer) },
  { page: PAGES.earlier, title: 'Fonts where people meet them: on opening, the style’s font field, adding a missing one (board 4)', status: 'exploration', decisions: 'D1306 (its notice superseded by D1051); D1056 (adding a font)', source: mock('fonts-4-open-picker-add.svg'), note: 'Proposal of 2026-11-16. Since then: the notice on opening is D1051 (page “Fonts in the document”), the style’s font field is fed by the catalogue (StyleFontPicker.vue), adding a font is Add font… (D1056); the desktop clients’ list of installed fonts is out of the g–k build.', design: () => svgBoard(`${MOCKS}/fonts-4-open-picker-add.svg`, 'fonts-4-open-picker-add', measurer) },
  { page: PAGES.earlier, title: 'Importing a file: its fonts and what stands in for each (board 5)', status: 'exploration', decisions: 'none yet (E3.13 slice c)', source: mock('fonts-5-import.svg'), note: 'One of the “three moments” (import, while working, export) the owner asked for; out of the g–k build, not built.', design: () => svgBoard(`${MOCKS}/fonts-5-import.svg`, 'fonts-5-import', measurer) },
  { page: PAGES.earlier, title: 'While working: “Arial, shown as Liberation Sans” (board 6)', status: 'exploration', decisions: 'none yet (E3.13 slice c)', source: mock('fonts-6-while-working.svg'), note: 'The stand-in chip, View ▸ Show Stand-in Fonts and the font field’s note; out of the g–k build, not built.', design: () => svgBoard(`${MOCKS}/fonts-6-while-working.svg`, 'fonts-6-while-working', measurer) },
  { page: PAGES.earlier, title: 'Exporting: each stand-in turns back into its font (board 7)', status: 'exploration', decisions: 'none yet (E3.13 slice c); exports already name the original font (CODE-42)', source: mock('fonts-7-export.svg'), note: 'The export’s Fonts section; out of the g–k build, not built.', design: () => svgBoard(`${MOCKS}/fonts-7-export.svg`, 'fonts-7-export', measurer) },
  { page: PAGES.earlier, title: 'Manage files of a collection (board 8, E3.13 f2a)', status: 'exploration', decisions: 'none yet', source: mock('fonts-8-manage-files.svg'), note: 'Drawn 2026-11-17, waiting for the owner’s agreement; no code.', design: () => svgBoard(`${MOCKS}/fonts-8-manage-files.svg`, 'fonts-8-manage-files', measurer) },
  { page: PAGES.earlier, title: 'The font banner when a document opens (E1.9)', status: 'superseded', decisions: 'D1306 (superseded in part by D1051, D1056, D1057), D1320 (superseded)', source: mock('requirements-01-font-banner.svg'), note: 'Replaced by the notice on opening (D1051): one line, only a missing font or another version, Fonts… and Dismiss; “Get” for administrators only is gone (D1057: every editor may ask, the server decides). The drop shadow of the banner is not brought in.', design: () => svgBoard(`${MOCKS}/requirements-01-font-banner.svg`, 'requirements-01-font-banner', measurer) },
  // architecture
  { page: PAGES.arch, title: 'Fonts inside the document: where each piece goes (slices g–k)', status: 'built', decisions: 'D1042–D1060', source: mock('e3-13-architecture-slices-g-k.svg'), note: 'Agreed 2026-11-30 and built; the notes of what changed in the build are in implementation-notes/fonts-in-document.md.', design: () => svgBoard(`${MOCKS}/e3-13-architecture-slices-g-k.svg`, 'e3-13-architecture-slices-g-k', measurer) },
  { page: PAGES.arch, title: 'Server settings ▸ Fonts: where the pieces live (slice f)', status: 'architecture', decisions: 'D1041', source: mock('e3-13-architecture-server-fonts.svg'), design: () => svgBoard(`${MOCKS}/e3-13-architecture-server-fonts.svg`, 'e3-13-architecture-server-fonts', measurer) },
  { page: PAGES.arch, title: 'Where the stand-in facts live (slices a + b)', status: 'architecture', decisions: 'D93, D905, D911', source: mock('e3-13-architecture-slices-a-b.svg'), design: () => svgBoard(`${MOCKS}/e3-13-architecture-slices-a-b.svg`, 'e3-13-architecture-slices-a-b', measurer) },
  { page: PAGES.arch, title: 'Where an importer finds a file’s font (CODE-43, CODE-44)', status: 'architecture', decisions: 'D93', source: mock('e3-13-import-fonts.svg'), design: () => svgBoard(`${MOCKS}/e3-13-import-fonts.svg`, 'e3-13-import-fonts', measurer) },
  { page: PAGES.arch, title: 'E1 architecture 3: the way back and the font report banner', status: 'architecture-superseded', decisions: 'D1312 (the way back); D1306, D1320 (the banner, superseded by D1051, D1057)', source: mock('e1-architecture-03-way-back-and-fonts.svg'), note: 'The way back stands; the font banner and its administrators-only “Get” are superseded by the notice on opening.', design: () => svgBoard(`${MOCKS}/e1-architecture-03-way-back-and-fonts.svg`, 'e1-architecture-03-way-back-and-fonts', measurer) },
]

// --- the pages ---
const stack = async (nodes, gap = 120) => {
  let y = 0
  for (const n of nodes) {
    const r = await layout(n, 0, y)
    y += r.h + gap
  }
  return nodes
}
const pageList = [
  ['Fonts · Overview', 'this page: what is where, its status and its decisions'],
  [PAGES.docs, 'Format ▸ Style ▸ Fonts… (editor, viewer), the notice on opening, Replace…; the mock-ups 3 and 10'],
  [PAGES.add, 'Add font… with the sign-in, Add to server…; the mock-up 9'],
  [PAGES.settings, 'the settings page and Add fonts…, the screenshots of slice f; the mock-ups 1 and 2'],
  [PAGES.get, 'E3.13 slice d: Get open fonts from font sources, agreed and not built yet; the mock-up 11'],
  [PAGES.earlier, 'the proposals of 2026-11-16 and 2026-11-17 that were not built, and the font banner that the notice replaced'],
  [PAGES.arch, 'the architecture pictures of E3.13 and E1'],
  ['Fonts · Components', 'the components the screens are made of'],
]
const pages = { 'Fonts · Overview': null }
for (const p of Object.values(PAGES)) {
  const designs = []
  for (const it of items.filter((i) => i.page === p)) designs.push(labelled(statusSet, it, await it.design()))
  pages[p] = await stack(designs)
}
pages['Fonts · Overview'] = await stack([overview(statusSet, items, pageList)])
pages['Fonts · Components'] = await stack([statusSet, f.status, f.mayGo, f.verdict, f.radio, f.notice, lib.button, lib.field, lib.glyph, d.grip, d.dialogHeader, d.checkbox, d.input], 48)

// --- the file ---
const c = penpot.createBuildContext()
c.addFile({ name: 'Claudia: fonts' })
ctx.fileId = c.currentFileId
c.addTokensLib(T.doc)
for (const [name, raw] of Object.entries(T.coreColors)) {
  const col = parseColorText(raw)
  c.addLibraryColor({ name, path: 'Claudia', color: col.hex, opacity: col.opacity })
}
for (const [name, t] of Object.entries(TYPE)) {
  const fs = fontSpecOf(name)
  const lh = t.lh === 'normal' ? normal.get(t) / t.size : t.lh
  c.addLibraryTypography({ name, path: 'Claudia', fontId: fs.fontId, fontFamily: fs.family, fontVariantId: fs.weight === 400 ? 'regular' : String(fs.weight), fontSize: String(fs.size), fontWeight: String(fs.weight), fontStyle: 'normal', lineHeight: String(Math.round(lh * 1000) / 1000), letterSpacing: String(fs.ls), textTransform: fs.transform })
}
for (const m of media) {
  const id = c.addFileMedia({ name: m.name, width: m.width, height: m.height }, new Blob([m.bytes], { type: 'image/png' }))
  m.shape.fill = { image: { id, width: m.width, height: m.height, mtype: 'image/png', name: m.name } }
}
for (const [name, nodes] of Object.entries(pages)) {
  c.addPage({ name })
  for (const n of nodes) {
    try {
      emit(c, n)
    } catch (e) {
      await measurer.close()
      console.error(name, e.message, JSON.stringify(e.explain ?? e.cause ?? null, null, 1)?.slice(0, 3000), e.data ? JSON.stringify(e.data).slice(0, 1500) : "")
      process.exit(1)
    }
  }
  c.closePage()
}
c.closeFile()
const bytes = await penpot.exportAsBytes(c)
writeFileSync(OUT, bytes)
await measurer.close()
console.log('wrote', OUT, bytes.length, 'bytes;', items.length, 'designs on', Object.keys(pages).length, 'pages')
