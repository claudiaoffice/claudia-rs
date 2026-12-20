// The check on the two VMs of `tests/vm/` (Taiga #1106), which `tests/vm/vms.sh check` runs on the host: in Firefox
// first, then Chromium (coding standards §2), as the device harness's runs. Never in CI, which has no VMs.
import { defineConfig, devices } from '@playwright/test'
import base, { browser } from './playwright.config.js'

export default defineConfig({
  ...base,
  testDir: './two-vms',
  timeout: 120_000,
  projects: [
    { name: 'firefox', use: { ...devices['Desktop Firefox'], ...browser('CLAUDIA_FIREFOX') } },
    { name: 'chromium', use: { ...devices['Desktop Chrome'], ...browser('CLAUDIA_CHROMIUM') } },
  ],
})
