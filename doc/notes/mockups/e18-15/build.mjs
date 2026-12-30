// Builds the PNG of the mock (mocks.mjs), from the repository's root, after `npm ci` in web/:
//   node doc/notes/mockups/e18-15/build.mjs [the web folder whose node_modules to use, web/ if not named]
import { createRequire } from 'node:module'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { rmSync, writeFileSync } from 'node:fs'
import { pageOf } from './mocks.mjs'

const here = dirname(fileURLToPath(import.meta.url))
const web = join(here, '../../../../web')
const packages = resolve(process.argv[2] ?? web)
const { chromium } = createRequire(join(packages, 'package.json'))('playwright')

const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1860, height: 1000 }, deviceScaleFactor: 1.5 })
const file = join(here, 'empty-windows.html')
writeFileSync(file, pageOf(web, packages))
try {
  await page.goto(pathToFileURL(file).href)
  await page.evaluate(() => document.fonts.ready)
  const size = await page.evaluate(() => ({ width: document.body.offsetWidth, height: document.body.offsetHeight }))
  await page.screenshot({ path: join(here, 'empty-windows.png'), fullPage: true, clip: { x: 0, y: 0, ...size } })
} finally {
  rmSync(file)
  await browser.close()
}
