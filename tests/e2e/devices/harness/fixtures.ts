// The fixtures of the device harness (D3019): `devices` starts real `claudia` programs, all stopped when the test
// ends; `openWindow` opens a browser page on a device. A test fails when a page logged an error to its console that is
// not expected today, and a test that fails shows what every device and page said.
import { test as base, type Page } from '@playwright/test'
import { HarnessDevices } from './devices.js'

/** The console errors the web client logs today only because the program does not serve yet what the page asks for,
 *  each matched as part of the message. The start page's presence socket (`web/app/lib/presence.ts`) is answered with
 *  the page, as the program serves protocol 3's presence on no socket; it goes with Taiga #1138 (protocol 3 removed). */
export const EXPECTED_TODAY = ['/api/presence']

/** What browsers log of a page whose device is gone: it follows its device at this address (D3214), and dials it every two
 *  seconds; and the start page asks for its documents, of which Chromium names no address. */
const DEVICE_GONE = ['/api/device/events', 'Failed to load resource: net::ERR_CONNECTION_REFUSED']

/** What a window needs of the device it is opened on: a harness device, or a VM's claudia (`vms.ts`). */
export interface WindowDevice {
  /** The device, as a failing test names it. */
  readonly name: string
  /** Whose device it is, for the test's own words. */
  readonly author: string
  /** The address of its page. */
  readonly url: string
  /** Whether the test stopped it. */
  readonly wasStopped?: boolean
}

/** A browser page on one device, with what its console said. */
export interface HarnessWindow {
  device: WindowDevice
  page: Page
  console: string[]
  /** The console errors a test expects of this page besides those of today, each matched as part of the message: as
   *  when the test kills its device, and the page dials it in vain until it is back. */
  expectedErrors: string[]
}

interface Fixtures {
  devices: HarnessDevices
  openWindow: (device: WindowDevice) => Promise<HarnessWindow>
}

export const test = base.extend<Fixtures>({
  // eslint-disable-next-line no-empty-pattern -- Playwright Test reads a fixture's needs from this pattern, and it needs none
  devices: async ({}, use, testInfo) => {
    const devices = new HarnessDevices(testInfo.outputPath('devices'))
    try {
      await use(devices)
    } finally {
      await devices.stopAll()
      if (testInfo.status !== testInfo.expectedStatus) await testInfo.attach('claudia devices', { body: devices.logsOfAll() })
    }
  },
  openWindow: async ({ browser }, use, testInfo) => {
    const opened: HarnessWindow[] = []
    await use(async (device) => {
      const page = await browser.newPage()
      const window: HarnessWindow = { device, page, console: [], expectedErrors: [] }
      page.on('console', (message) => window.console.push(`${message.type()}: ${message.text()}`))
      opened.push(window)
      return window
    })
    const said = opened.map((window) => [`window on ${window.device.name}:`, ...window.console].join('\n')).join('\n')
    if (testInfo.status !== testInfo.expectedStatus) await testInfo.attach('browser windows', { body: said })
    for (const window of opened) await window.page.close()
    const unexpected = opened.flatMap((window) => {
      const gone = window.device.wasStopped ? DEVICE_GONE : []
      return unexpectedConsoleErrors(window.console, [...window.expectedErrors, ...gone])
    })
    if (unexpected.length) throw new Error(`a window logged errors to its console:\n${unexpected.join('\n')}`)
  },
})

/** The errors among `console`'s lines, but for those expected today and those of `alsoExpected`. */
export function unexpectedConsoleErrors(console: string[], alsoExpected: string[] = []): string[] {
  const expected = [...EXPECTED_TODAY, ...alsoExpected]
  return console.filter((line) => line.startsWith('error: ') && !expected.some((each) => line.includes(each)))
}

export { expect } from '@playwright/test'
