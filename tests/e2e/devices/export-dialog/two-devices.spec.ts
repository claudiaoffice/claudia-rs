// doc/specs/e18-10/word-export.feature with somebody on another device (Taiga #1235): Ana's file has what her window shows.
import { POLL, SHOW_MS } from '../harness/composes-window.js'
import { ExportDialog, wordParagraphs } from '../harness/export-dialog.js'
import { FAR_AWAY, FOX, WITHIN_5_SECONDS, bothKeep, breakNetwork, expect, test } from '../harness/two-devices.js'

test('Cem is typing in the same text', async ({ two }) => {
  const { anaWindow, benWindow: cems } = two
  const HURRY = `Hurry! ${FAR_AWAY}`
  await cems.caretAtStartOf(FAR_AWAY)
  await cems.type('Hurry! ')
  await expect.poll(() => anaWindow.paragraphs(), { timeout: SHOW_MS, intervals: POLL }).toEqual([FOX, HURRY])
  const exporting = await ExportDialog.on(anaWindow)
  // He is still typing: each letter keeps his words from being a step before Ana presses Export.
  await cems.type('No')
  await expect.poll(() => anaWindow.paragraphs(), { timeout: SHOW_MS, intervals: POLL }).toEqual([FOX, `Hurry! No${FAR_AWAY}`])
  expect(wordParagraphs(await exporting.saves())).toEqual([FOX, `Hurry! No${FAR_AWAY}`])
  await cems.type('w ')
  await cems.settle()
  expect(await cems.note()).toBe('')
  await bothKeep(two, [FOX, `Hurry! Now ${FAR_AWAY}`])
})

test('Ana and Cem have each written while they were apart', async ({ two }) => {
  const { anaWindow, benWindow: cems } = two
  await breakNetwork(two)
  await anaWindow.caretAfter('away')
  await cems.caretAfter('away')
  await Promise.all([anaWindow.type(' By train.'), cems.type(' By car.')])
  await Promise.all([anaWindow.settle(), cems.settle()])
  await two.network.back()
  await expect.poll(async () => (await anaWindow.alsoWrote()).length, { timeout: 2 * WITHIN_5_SECONDS, intervals: POLL }).toBe(1)
  expect(wordParagraphs(await (await ExportDialog.on(anaWindow)).saves())).toEqual([FOX, `${FAR_AWAY} By train.`])
  expect(wordParagraphs(await (await ExportDialog.on(cems)).saves())).toEqual([FOX, `${FAR_AWAY} By car.`])
})
