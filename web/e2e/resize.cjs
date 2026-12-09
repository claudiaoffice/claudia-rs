// Resizing rows and columns by dragging a border in the headers (D135, D215), in a real browser: the live "px · %"
// label, the sizes after the release, a selection of whole columns scaled by one share, and one Undo for one drag.
// The drag itself lives in `web/app/lib/line-resize.ts` (E11.9 #879); its unit tests cannot hold a mouse.
const { launch } = require('./browser.cjs')
const assert = require('node:assert/strict')

const URL = process.env.URL ?? 'http://127.0.0.1:8765/?app=computes'
const SHOTS = process.env.SHOTS ?? '/tmp/shots'
const DOC = `resize-${Date.now() % 100000}`
const log = (...a) => console.log(...a)

const ROW_HEADER = 52 // the width of the row numbers
const COL_HEADER = 26 // the height of the column letters
const COL = 96 // a column's default width
const ROW = 26 // a row's default height

/** The box of the cell that shows `text`, relative to the viewport. */
async function boxOf(page, text) {
  const view = await page.locator('.viewport').boundingBox()
  const cell = page.locator('.cell', {
    has: page.locator(`.words:text-is("${text}")`),
  })
  const box = await cell.boundingBox()
  assert.ok(box, `the cell "${text}" is on the screen`)
  return {
    left: box.x - view.x,
    top: box.y - view.y,
    width: box.width,
    height: box.height,
  }
}
/** Wait until the cell that shows `text` has `width` and `height` (whole pixels). */
async function waitSize(page, text, width, height) {
  let box
  for (let i = 0; i < 60; i++) {
    box = await boxOf(page, text)
    if (Math.round(box.width) === width && Math.round(box.height) === height) return box
    await page.waitForTimeout(100)
  }
  throw new Error(`"${text}" is ${Math.round(box.width)} × ${Math.round(box.height)}, not ${width} × ${height}`)
}
/** Press at viewport point (x, y), move by (dx, dy) and check the live label on the way, then let go. */
async function dragBorder(page, x, y, dx, dy, label) {
  const view = await page.locator('.viewport').boundingBox()
  await page.mouse.move(view.x + x, view.y + y)
  await page.mouse.down()
  await page.mouse.move(view.x + x + dx, view.y + y + dy, { steps: 8 })
  assert.equal((await page.locator('.size-tag').textContent()).trim(), label, 'the live label beside the border')
  await page.screenshot({
    path: `${SHOTS}/r-${label.replace(/\W+/g, '-')}.png`,
  })
  await page.mouse.up()
  await page.waitForSelector('.size-tag', { state: 'detached' })
}
async function type(page, row, col, input) {
  const view = await page.locator('.viewport').boundingBox()
  await page.mouse.click(view.x + ROW_HEADER + col * COL + 40, view.y + COL_HEADER + row * ROW + 13)
  await page.keyboard.type(input)
  await page.keyboard.press('Enter')
}
async function clickHeader(page, x) {
  const view = await page.locator('.viewport').boundingBox()
  await page.mouse.click(view.x + x, view.y + COL_HEADER / 2)
}

;(async () => {
  const browser = await launch()
  const context = await browser.newContext({
    viewport: { width: 1360, height: 800 },
  })
  const page = await context.newPage()
  const errors = []
  page.on('pageerror', (e) => errors.push('pageerror: ' + e.message))
  page.on('console', (m) => m.type() === 'error' && errors.push('console: ' + m.text()))
  try {
    await page.goto(URL)
    await page.fill('input[name=document]', DOC)
    await page.fill('input[name=user]', 'ann')
    await page.fill('input[name=password]', 'Ann-has-a-Password-1')
    await page.click('text=Create document')
    await page.waitForSelector('[data-testid=recovery-key]')
    await page.check('.modal input[type=checkbox]')
    await page.click('.modal button:text-is("Continue")')
    await page.waitForSelector('.viewport')
    await page.waitForFunction(() => document.querySelector('.health.open'))

    // the cells measured: A1 B1 C1 D1 and A2 A3
    for (const [col, text] of ['a1', 'b1', 'c1', 'd1'].entries()) await type(page, 0, col, text)
    await type(page, 1, 0, 'a2')
    await type(page, 2, 0, 'a3')
    await waitSize(page, 'd1', COL, ROW)
    await waitSize(page, 'b1', COL, ROW)

    // 1. the border after B, dragged 48 px to the right: B is 144 wide, C moves along, A and the rows stay
    const bEnd = ROW_HEADER + 2 * COL
    await page.mouse.move(
      (await page.locator('.viewport').boundingBox()).x + bEnd,
      (await page.locator('.viewport').boundingBox()).y + COL_HEADER / 2,
    )
    await page.waitForSelector('.viewport.resize-col')
    await dragBorder(page, bEnd, COL_HEADER / 2, 48, 0, '144 px · +50%')
    await waitSize(page, 'b1', 144, ROW)
    assert.equal(Math.round((await boxOf(page, 'c1')).left), bEnd + 48, 'C starts where B now ends')
    await waitSize(page, 'a1', COL, ROW)
    log('a column border: ok')

    // 2. the border under row 2, dragged 26 px down: row 2 is twice as high, row 3 moves along
    const twoEnd = COL_HEADER + 2 * ROW
    await dragBorder(page, ROW_HEADER / 2, twoEnd, 0, 26, '52 px · +100%')
    await waitSize(page, 'a2', COL, 52)
    assert.equal(Math.round((await boxOf(page, 'a3')).top), twoEnd + 26, 'row 3 starts where row 2 now ends')
    await waitSize(page, 'a1', COL, ROW)
    log('a row border: ok')

    // 3. columns B:C selected whole, the border after B dragged from 144 to 192: C (96) grows by the same share, to 128
    await clickHeader(page, ROW_HEADER + COL + 72) // B (a Shift-click on a header selects only that column)
    await page.keyboard.press('Shift+ArrowRight') // B:C
    await dragBorder(page, bEnd + 48, COL_HEADER / 2, 48, 0, '192 px · +33%')
    await waitSize(page, 'b1', 192, ROW)
    await waitSize(page, 'c1', 128, ROW)
    await waitSize(page, 'd1', COL, ROW)
    log('a selection of columns, by one share: ok')

    // 4. one drag is one change: Undo takes B and C back together
    await page.keyboard.press('Control+z')
    await waitSize(page, 'b1', 144, ROW)
    await waitSize(page, 'c1', COL, ROW)
    log('one Undo for one drag: ok')

    assert.deepEqual(errors, [], 'no errors in the browser: ' + errors.join(' | '))
    log('all ok')
  } catch (e) {
    await page.screenshot({ path: `${SHOTS}/r-failure.png` }).catch(() => undefined)
    console.error('FAILED:', e.message, errors)
    process.exitCode = 1
  } finally {
    await browser.close()
  }
})()
