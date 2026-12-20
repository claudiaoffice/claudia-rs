// The device harness's runs (D3019): in Firefox first, then Chromium (coding standards §2). One test at a time: the
// scenarios act within a lock's idle time of 2 seconds, and a debug claudia and browsers side by side on a small CI
// runner could take longer than that to answer. `$CLAUDIA_CHROMIUM` and `$CLAUDIA_FIREFOX` name browsers already
// there instead of Playwright's own.
import { defineConfig, devices } from '@playwright/test'

const browser = (variable: string) => (process.env[variable] ? { launchOptions: { executablePath: process.env[variable] } } : {})

/** The convergence tests, which open no browser. */
const CONVERGENCE = 'convergence/**/*.spec.ts'

export default defineConfig({
  testDir: '.',
  testMatch: '**/*.spec.ts',
  timeout: 60_000,
  workers: 1,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  projects: [
    { name: 'firefox', testIgnore: CONVERGENCE, use: { ...devices['Desktop Firefox'], ...browser('CLAUDIA_FIREFOX') } },
    { name: 'chromium', testIgnore: CONVERGENCE, use: { ...devices['Desktop Chrome'], ...browser('CLAUDIA_CHROMIUM') } },
    // Devices with windows scripted over protocol 4 and no browser (Taiga #1064): run once, not once per browser.
    { name: 'processes', testMatch: CONVERGENCE },
  ],
})
