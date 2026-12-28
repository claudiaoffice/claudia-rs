// The device harness's runs (D3019): in Firefox first, then Chromium (coding standards §2). One test at a time: the
// scenarios act within a lock's idle time of 2 seconds, and a debug claudia and browsers side by side on a small CI
// runner could take longer than that to answer. `$CLAUDIA_CHROMIUM` and `$CLAUDIA_FIREFOX` name browsers already
// there instead of Playwright's own. The check on two VMs is left out here: it needs them, and runs by
// `playwright.vms.config.ts`.
import { defineConfig, devices } from '@playwright/test'

export const browser = (variable: string) => (process.env[variable] ? { launchOptions: { executablePath: process.env[variable] } } : {})

/** The tests that open no browser: convergence, and what of an import needs no dialog (Taiga #1233). */
const NO_BROWSER = ['convergence/**/*.spec.ts', 'imports/**/*.spec.ts']
/** The check on two VMs, which `playwright.vms.config.ts` runs. */
const TWO_VMS = 'two-vms/**'

export default defineConfig({
  testDir: '.',
  testMatch: '**/*.spec.ts',
  // Most of it is for signing in: every person on every device, and again after each restart (D3192).
  timeout: 120_000,
  workers: 1,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  projects: [
    { name: 'firefox', testIgnore: [...NO_BROWSER, TWO_VMS], use: { ...devices['Desktop Firefox'], ...browser('CLAUDIA_FIREFOX') } },
    { name: 'chromium', testIgnore: [...NO_BROWSER, TWO_VMS], use: { ...devices['Desktop Chrome'], ...browser('CLAUDIA_CHROMIUM') } },
    // Devices with windows scripted over protocol 4 and no browser (Taiga #1064): run once, not once per browser.
    { name: 'processes', testMatch: NO_BROWSER },
  ],
})
