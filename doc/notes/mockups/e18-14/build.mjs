// Builds the PNGs of the mocks (mocks.mjs), from the repository's root, after `npm ci` in web/:
//   node doc/notes/mockups/e18-14/build.mjs
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { rmSync, writeFileSync } from 'node:fs'
import { mocks } from './mocks.mjs'

const here = dirname(fileURLToPath(import.meta.url))
const { chromium } = createRequire(join(here, '../../../../web/package.json'))('playwright')

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1.5 })
for (const { name, html } of mocks) {
  const file = join(here, `${name}.html`)
  writeFileSync(file, html)
  await page.goto(pathToFileURL(file).href)
  await page.evaluate(() => document.fonts.ready)
  const size = await page.evaluate(() => ({ width: document.body.scrollWidth, height: document.body.offsetHeight }))
  await page.screenshot({ path: join(here, `${name}.png`), fullPage: true, clip: { x: 0, y: 0, ...size } })
  rmSync(file)
}
await browser.close()
