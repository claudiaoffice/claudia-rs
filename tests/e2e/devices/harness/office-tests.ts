// What the scenarios of importing and exporting begin with, whatever the file format (E18.10): Ana's front page, or her window on
// "Report".
import { ComposesWindow, startScenarioDevice } from './composes-window.js'
import type { HarnessDevice } from './devices.js'
import { DeviceSocket } from './export-dialog.js'
import { test } from './fixtures.js'
import { ImportDialog } from './import-dialog.js'

/** Ana's device, and the front page on which she imports. */
export const importTest = test.extend<{ ana: HarnessDevice; dialog: ImportDialog }>({
  ana: async ({ devices }, use) => {
    await use(await startScenarioDevice(devices))
  },
  dialog: async ({ ana, openWindow }, use) => {
    await use(await ImportDialog.on(await openWindow(ana)))
  },
})

/** Presses Import, and gives the window of the new document. */
export const imported = (dialog: ImportDialog) => ComposesWindow.openedBy(dialog.window, () => dialog.button('Import').click())

/** What "Report" says. */
export const REPORT = ['Dear Ben,', 'Meet me at noon.']

/** Ana's window on "Report", with the background's two paragraphs, and what stands between it and her device. */
export interface Desk {
  ana: HarnessDevice
  report: ComposesWindow
  between: DeviceSocket
}

export const exportTest = test.extend<{ desk: Desk }>({
  desk: async ({ devices, openWindow }, use) => {
    const ana = await startScenarioDevice(devices)
    const window = await openWindow(ana)
    const between = await DeviceSocket.of(window.page)
    const report = await ComposesWindow.create(window, 'Report', 'Ana\'s window')
    await report.write(...REPORT)
    await use({ ana, report, between })
  },
})
