// Builds a Penpot file from mocks drawn as HTML pages: a page of layers for each mock (html-import.mjs), and the
// components they use. It needs no running web app: the fonts are the @fontsource packages in web/node_modules.
import * as penpot from '@penpot/library'
import { chromium } from 'playwright-core'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { dirname, resolve } from 'node:path'
import { buildTokens, TYPE, fontSpecOf } from './tokens.mjs'
import { createMeasurer } from './measure.mjs'
import { configure, emit, layout, parseColorText } from './model.mjs'
import { buildLibrary } from './library.mjs'
import { mockBoard, readMock } from './html-import.mjs'

const HERE = dirname(fileURLToPath(import.meta.url))
const REPO = resolve(HERE, '../../..')
const ARGS = ['--no-sandbox', '--font-render-hinting=none']
/** `mocks`: `{ name, title, html }`; `name`: the file's name in Penpot; `fileKey`: what the ids are made from. */
export async function buildMockFile({ name, fileKey, mocks, out }) {
  mkdirSync('out', { recursive: true })

  // a page with the product's fonts, for measuring
  const FACES = [['Inter', 'inter', [400, 500, 600, 700]], ['Fraunces', 'fraunces', [400, 500, 700]], ['JetBrains Mono', 'jetbrains-mono', [400, 500]], ['Sacramento', 'sacramento', [400]]]
  const face = (family, folder, weight) => `@font-face{font-family:'${family}';font-weight:${weight};src:url(data:font/woff2;base64,${readFileSync(`${REPO}/web/node_modules/@fontsource/${folder}/files/${folder}-latin-${weight}-normal.woff2`).toString('base64')})}`
  writeFileSync('out/fonts.html', `<!doctype html><meta charset="utf-8"><style>${FACES.flatMap(([family, folder, weights]) => weights.map((w) => face(family, folder, w))).join('')}</style><body>`)
  const measurer = await createMeasurer({ url: pathToFileURL(resolve('out/fonts.html')).href, args: ['--font-render-hinting=none'] })

  const normal = new Map()
  for (const [name, t] of Object.entries(TYPE)) if (t.lh === 'normal') normal.set(t, await measurer.lineHeight({ ...fontSpecOf(name), lh: 'normal' }))
  const T = buildTokens({ cssFile: `${REPO}/web/app/assets/tokens.css`, lineHeightOf: (t) => normal.get(t) })
  const tokens = T.resolver()
  const ctx = configure({ tokens, measurer, fileKey, fileId: null })

  const lib = buildLibrary()
  const pages = {}
  const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH, args: ARGS })
  const page = await browser.newPage({ viewport: { width: 1600, height: 1000 } })
  for (const mock of mocks) {
    writeFileSync(`out/${mock.name}.html`, mock.html)
    await page.goto(pathToFileURL(resolve(`out/${mock.name}.html`)).href)
    await page.evaluate(() => document.fonts.ready)
    pages[mock.title] = [mockBoard(mock.title, await readMock(page), { tokens, lib })]
  }
  await browser.close()
  pages.Components = [lib.button, lib.appIcon, lib.glyph, lib.wordmark]
  for (const nodes of Object.values(pages)) {
    let y = 0
    for (const n of nodes) y += (await layout(n, 0, y)).h + 48
  }

  const c = penpot.createBuildContext()
  c.addFile({ name })
  ctx.fileId = c.currentFileId
  c.addTokensLib(T.doc)
  for (const [name, raw] of Object.entries(T.coreColors)) {
    const col = parseColorText(raw)
    c.addLibraryColor({ name, path: 'Claudia', color: col.hex, opacity: col.opacity })
  }
  for (const [name, t] of Object.entries(TYPE)) {
    const fs = fontSpecOf(name)
    const lh = t.lh === 'normal' ? normal.get(t) / t.size : t.lh
    c.addLibraryTypography({ name, path: 'Claudia', fontId: fs.fontId, fontFamily: fs.family, fontVariantId: fs.weight === 400 ? 'regular' : String(fs.weight), fontSize: String(fs.size), fontWeight: String(fs.weight), fontStyle: fs.style, lineHeight: String(Math.round(lh * 1000) / 1000), letterSpacing: String(fs.ls), textTransform: fs.transform })
  }
  for (const [name, nodes] of Object.entries(pages)) {
    c.addPage({ name })
    for (const n of nodes) emit(c, n)
    c.closePage()
  }
  c.closeFile()
  const bytes = await penpot.exportAsBytes(c)
  writeFileSync(out, bytes)
  await measurer.close()
  console.log('wrote', out, bytes.length, 'bytes')
}
