// Builds connection-indicator.penpot: the connection indicator and its panel (E18.3), in one file of its own.
//
//   CHROME_PATH=<a Chromium> node build-connection.mjs out/connection-indicator.penpot
//
// It needs no running web app: text is measured with the @fontsource packages in web/node_modules.
import * as penpot from '@penpot/library'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { dirname, resolve } from 'node:path'
import { buildTokens, TYPE, fontSpecOf } from './src/tokens.mjs'
import { createMeasurer } from './src/measure.mjs'
import { configure, emit, layout, parseColorText } from './src/model.mjs'
import { buildLibrary } from './src/library.mjs'
import { buildConnectionLibrary, connectionBoard } from './src/connection.mjs'

const HERE = dirname(fileURLToPath(import.meta.url))
const REPO = resolve(HERE, '../..')
const OUT = process.argv[2] ?? 'out/connection-indicator.penpot'
mkdirSync('out', { recursive: true })

// a page with the product's fonts, for measuring
const FACES = [['Inter', 'inter', [400, 500, 600, 700]], ['Fraunces', 'fraunces', [400, 500, 700]], ['JetBrains Mono', 'jetbrains-mono', [400]], ['Sacramento', 'sacramento', [400]]]
const face = (family, folder, weight) => `@font-face{font-family:'${family}';font-weight:${weight};src:url(data:font/woff2;base64,${readFileSync(`${REPO}/web/node_modules/@fontsource/${folder}/files/${folder}-latin-${weight}-normal.woff2`).toString('base64')})}`
writeFileSync('out/fonts.html', `<!doctype html><meta charset="utf-8"><style>${FACES.flatMap(([family, folder, weights]) => weights.map((w) => face(family, folder, w))).join('')}</style><body>`)
const measurer = await createMeasurer({ url: pathToFileURL(resolve('out/fonts.html')).href, args: ['--font-render-hinting=none'] })

const normal = new Map()
for (const [name, t] of Object.entries(TYPE)) if (t.lh === 'normal') normal.set(t, await measurer.lineHeight({ ...fontSpecOf(name), lh: 'normal' }))
const T = buildTokens({ cssFile: `${REPO}/web/app/assets/tokens.css`, lineHeightOf: (t) => normal.get(t) })
const tokens = T.resolver()
const ctx = configure({ tokens, measurer, fileKey: 'connection-indicator', fileId: null })

const lib = buildLibrary()
const parts = buildConnectionLibrary(tokens)
const pages = {
  'Connection indicator': [connectionBoard(lib, parts)],
  Components: [parts.indicator, parts.person, parts.device, parts.fold, parts.bar, lib.wordmark, lib.appIcon],
}
for (const nodes of Object.values(pages)) {
  let y = 0
  for (const n of nodes) y += (await layout(n, 0, y)).h + 48
}

const c = penpot.createBuildContext()
c.addFile({ name: 'Claudia: connection indicator' })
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
writeFileSync(OUT, bytes)
await measurer.close()
console.log('wrote', OUT, bytes.length, 'bytes')
