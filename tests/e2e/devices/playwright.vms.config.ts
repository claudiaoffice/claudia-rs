// The check on the two VMs of `tests/vm/` (Taiga #1106), which `tests/vm/vms.sh check` runs on the host: in Firefox
// first, then Chromium (coding standards §2), as the device harness's runs. Never in CI, which has no VMs.
import { defineConfig } from '@playwright/test'
import base from './playwright.config.js'

export default defineConfig({
  ...base,
  testDir: './two-vms',
  testIgnore: [],
  timeout: 120_000,
})
