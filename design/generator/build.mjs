// Builds claudia-front-page.penpot: tokens first, then the library, then the front page made of it.
import * as penpot from '@penpot/library'
import { writeFileSync, mkdirSync } from 'node:fs'
import { buildTokens, TYPE, fontSpecOf } from './src/tokens.mjs'
import { createMeasurer } from './src/measure.mjs'
import { configure, emit, layout, newId, parseColorText } from './src/model.mjs'
import { buildLibrary } from './src/library.mjs'
import { foundations, frontPage, laterFoundations, librarySheets } from './src/pages.mjs'
import { buildDialogLibrary, searchPages, stylesPages } from './src/dialogs.mjs'
import { buildWorkspaceLibrary, insertBar, slidesInComputes } from './src/workspace.mjs'
import { bothPanelsScreens, buildWorkflowLibrary, scrapbookFirstVersionScreens, scrapbookPanelScreens, scrapbookRightScreens, workflowPages } from './src/workflow.mjs'
import { aiProviderPages, buildAiProviderLibrary } from './src/aiprovider.mjs'

const REPO = process.env.CLAUDIA_REPO ?? '/home/claude/claudia'
const OUT = process.argv[2] ?? 'out/claudia-front-page.penpot'
const URL_ = process.env.CLAUDIA_URL ?? 'http://127.0.0.1:8765/'

const measurer = await createMeasurer({ url: URL_, cacheFile: 'out/measure-cache.json' })
mkdirSync('out', { recursive: true })

// 1. tokens (line-height: normal is what the browser says for the font, so measure it)
const normal = new Map()
for (const [name, t] of Object.entries(TYPE)) if (t.lh === 'normal') normal.set(t, await measurer.lineHeight({ ...fontSpecOf(name), lh: 'normal' }))
const T = buildTokens({ cssFile: `${REPO}/web/app/assets/tokens.css`, lineHeightOf: (t) => normal.get(t) })
const tokens = T.resolver()

const ctx = configure({ tokens, measurer, fileKey: 'claudia-front-page', fileId: null })

// 2. the trees
const lib = buildLibrary()
// the names the file's owner gave these layers in Penpot (after the ids were made, which come from the names)
for (const [k, n] of [['filter', 'Atoms / Filter'], ['search', 'Atoms / Search field'], ['dashed', 'Atoms / Dashed button'], ['wordmark', 'Atoms / Wordmark'], ['summary', 'Molecules / Document summary']]) lib[k].name = n
const ch52 = (await measurer.text({ ...fontSpecOf('body') }, '0'.repeat(52))).width
const found = foundations(T)
const front = await frontPage(lib, { tokens, ch52 })
// the dialogs come last: the ids of the shapes above come from the order they were made in, and must not move
const dialogs = buildDialogLibrary(lib)

const stack = async (nodes, gap = 48, x = 0) => {
  let y = 0
  for (const n of nodes) {
    const r = await layout(n, x, y)
    y += r.h + gap
  }
  return nodes
}
const pages = {
  Foundations: await stack(found),
  Icons: await stack([lib.appIcon, lib.glyph]),
  Components: await stack([lib.button, lib.rowAction, lib.field, lib.search, lib.dashed, lib.filter, lib.wordmark, lib.place, lib.docRow, lib.summary, lib.kind]),
  'Front page': await stack([front]),
  'Dialog components': await stack(Object.values(dialogs)),
  'Styles dialog': await stack(stylesPages(dialogs, lib)),
  'Search & replace': await stack(searchPages(dialogs)),
}
// the workspace after everything above, pages included (they make shapes too), for the same reason
pages['Workspace foundations'] = await stack(laterFoundations(T))
const workspace = buildWorkspaceLibrary()
pages['Workspace components'] = await stack(Object.values(workspace))
pages['E6.31 Slides in computes'] = await stack(slidesInComputes(workspace, dialogs, lib), 120)
// the workflow (E16) comes after the workspace, for the same reason
const wf = buildWorkflowLibrary()
const wfPages = workflowPages(lib, wf, workspace)
pages['Workflow components'] = await stack(Object.values(wf))
pages['E16 Corkboard'] = await stack(wfPages.cork, 120)
pages['E16 Quiet mode'] = await stack(wfPages.quiet, 120)
pages['E16 Scrapbook'] = await stack(wfPages.scrapbook, 120)
// E7.11 Claude as an AI provider comes last of all, for the same reason
const ai = buildAiProviderLibrary()
const aiPages = aiProviderPages(lib, ai, dialogs, workspace)
pages['AI provider components'] = await stack(Object.values(ai))
pages['E7.11 Server settings AI'] = await stack(aiPages.settings, 120)
pages['E7.11 AI states'] = await stack(aiPages.states, 120)
pages["E7.11 Owners' consent"] = await stack(aiPages.consent, 120)
pages['E7.11 Chat panel'] = await stack(aiPages.chat, 120)
// the scrapbook as a floating panel (D1117), being tried out, after everything else for the same reason
pages['E16 Scrapbook panel'] = await stack(scrapbookPanelScreens(lib, wf, dialogs, () => insertBar(workspace), workspace), 120)
pages['E16 Scrapbook panel, right'] = await stack(scrapbookRightScreens(lib, wf, dialogs, () => insertBar(workspace), workspace), 120)
pages['E16 Scrapbook and Search & replace'] = await stack(bothPanelsScreens(lib, wf, dialogs, () => insertBar(workspace), workspace), 120)
pages['E16 Scrapbook, first version'] = await stack(scrapbookFirstVersionScreens(lib, wf, dialogs, () => insertBar(workspace), workspace), 120)
void librarySheets

// 3. the file
const c = penpot.createBuildContext()
c.addFile({ name: 'Claudia: front page' })
ctx.fileId = c.currentFileId
c.addTokensLib(T.doc)

for (const [name, raw] of Object.entries(T.coreColors)) {
  const col = parseColorText(raw)
  c.addLibraryColor({ name, path: 'Claudia', color: col.hex, opacity: col.opacity })
}
for (const [name, t] of Object.entries(TYPE)) {
  const f = fontSpecOf(name)
  const lh = t.lh === 'normal' ? normal.get(t) / t.size : t.lh
  c.addLibraryTypography({
    name,
    path: 'Claudia',
    fontId: f.fontId,
    fontFamily: f.family,
    fontVariantId: f.weight === 400 ? 'regular' : String(f.weight),
    fontSize: String(f.size),
    fontWeight: String(f.weight),
    fontStyle: 'normal',
    lineHeight: String(Math.round(lh * 1000) / 1000),
    letterSpacing: String(f.ls),
    textTransform: f.transform,
  })
}

for (const [name, nodes] of Object.entries(pages)) {
  c.addPage({ name })
  for (const n of nodes) emit(c, n)
  c.closePage()
}
c.closeFile()
const bytes = await penpot.exportAsBytes(c)
writeFileSync(OUT, bytes)
await measurer.close()
console.log('wrote', OUT, bytes.length, 'bytes')
void newId
