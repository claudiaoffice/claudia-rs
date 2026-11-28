// The one way a script of web/e2e starts its browser (CODE-17, D1453).
//
// Chromium is Playwright's own, or the one $CLAUDIA_CHROMIUM names: a browser already on this computer, for a computer
// that cannot download Playwright's (the same variable the Python tests read). CLAUDIA_E2E_BROWSER=firefox starts Firefox instead, as for
// the Python specs (not BROWSER, which many desktops set for their default browser);
// most scripts are only run in Chromium (PROC-47).
const { chromium, firefox } = require('playwright')

/** The browser this run asks for, started. */
function launch() {
  if (process.env.CLAUDIA_E2E_BROWSER === 'firefox') return firefox.launch()
  const own = process.env.CLAUDIA_CHROMIUM
  return chromium.launch(own ? { executablePath: own } : {})
}

const KIND = { computes: 'Table', composes: 'Text', creates: 'Slides' }

/** A new document on the server of all three apps asks for its kind (sheet 10); the page's address says which app the
 * script is for (`?app=`, D433), so that is the kind it picks. A server of one app asks nothing, and then this does nothing. */
async function chooseKind(page) {
  const app = new URL(page.url()).searchParams.get('app')
  const kind = app === null ? undefined : KIND[app]
  if (kind === undefined) return
  const radio = page.locator('.kinds [role=radio]').filter({ hasText: new RegExp(`^\\s*${kind}\\s*$`) })
  if ((await radio.count()) > 0) await radio.click()
}

module.exports = { launch, chooseKind }
