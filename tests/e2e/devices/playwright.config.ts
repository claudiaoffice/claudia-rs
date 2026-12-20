// The device harness's runs (D3019): each test starts its own devices on free ports, so files run side by side; in
// Firefox first, then Chromium (coding standards §2). `$CLAUDIA_CHROMIUM` and `$CLAUDIA_FIREFOX` name browsers already
// there instead of Playwright's own.
import { defineConfig, devices } from '@playwright/test'

const browser = (variable: string) => (process.env[variable] ? { launchOptions: { executablePath: process.env[variable] } } : {})

export default defineConfig({
  testDir: '.',
  testMatch: '**/*.spec.ts',
  timeout: 60_000,
  forbidOnly: !!process.env.CI,
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  projects: [
    { name: 'firefox', use: { ...devices['Desktop Firefox'], ...browser('CLAUDIA_FIREFOX') } },
    { name: 'chromium', use: { ...devices['Desktop Chrome'], ...browser('CLAUDIA_CHROMIUM') } },
  ],
})
