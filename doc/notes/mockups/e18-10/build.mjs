// Draws the mocks (mocks.mjs) as SVG with their fonts inside, and a PNG of each, from the repository's root:
//   node doc/notes/mockups/e18-10/build.mjs [the web folder whose node_modules to use, web/ if not named]
import { createRequire } from 'node:module'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { readFileSync, writeFileSync } from 'node:fs'
import { draw } from './draw.mjs'
import { mocks } from './mocks.mjs'

const here = dirname(fileURLToPath(import.meta.url))
const web = resolve(process.argv[2] ?? join(here, '../../../../web'))
const { chromium } = createRequire(join(web, 'package.json'))('playwright')
const face = (family, weight, file) =>
  `@font-face{font-family:'${family}';font-weight:${weight};src:url(data:font/woff2;base64,${readFileSync(join(web, 'node_modules/@fontsource', file)).toString('base64')}) format('woff2')}`
const fonts = [
  ...[400, 500, 600].map((w) => face('Inter', w, `inter/files/inter-latin-${w}-normal.woff2`)),
  face('Fraunces', 400, 'fraunces/files/fraunces-latin-400-normal.woff2'),
].join('')
const shadow = '<filter id="shadow" x="-10%" y="-10%" width="120%" height="125%"><feDropShadow dx="0" dy="6" stdDeviation="10" flood-color="#1f1a33" flood-opacity=".1"/></filter>'

const browser = await chromium.launch()
const page = await browser.newPage({ deviceScaleFactor: 1.5 })
for (const { name, ...mock } of mocks) {
  await page.setContent(`<style>${fonts}body{margin:0}</style>`)
  await page.evaluate(() => Promise.all([...document.fonts].map((font) => font.load())))
  const { width, height, svg } = await page.evaluate(`(${draw})(${JSON.stringify(mock)})`)
  const file = `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}"><title>E18.10 · ${mock.title}</title><style>${fonts}</style><defs>${shadow}</defs><rect width="${width}" height="${height}" fill="#dcd8e4"/>${svg}</svg>\n`
  writeFileSync(join(here, `${name}.svg`), file)
  await page.setViewportSize({ width, height })
  await page.setContent(`<style>body{margin:0}svg{display:block}</style>${file}`)
  await page.evaluate(() => document.fonts.ready)
  await page.screenshot({ path: join(here, `${name}.png`) })
}
await browser.close()
