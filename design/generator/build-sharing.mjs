// Builds sharing.penpot: inviting with a one-time code, sending a document, and places (E18.14), in one file of its own.
//
//   CHROME_PATH=<a Chromium> node build-sharing.mjs out/sharing.penpot
//
// The mocks are drawn in doc/notes/mockups/e18-14/mocks.mjs; src/mock-file.mjs makes layers of them. It needs no
// running web app: the fonts are the @fontsource packages in web/node_modules.
import { mocks } from '../../doc/notes/mockups/e18-14/mocks.mjs'
import { buildMockFile } from './src/mock-file.mjs'

await buildMockFile({ name: 'Claudia: sharing', fileKey: 'sharing', mocks, out: process.argv[2] ?? 'out/sharing.penpot' })
