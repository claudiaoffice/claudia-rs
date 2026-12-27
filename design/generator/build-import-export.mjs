// Builds import-export.penpot: what does not come along when a text is imported or exported (E18.10), in one file of its
// own.
//
//   CHROME_PATH=<a Chromium> node build-import-export.mjs out/import-export.penpot
//
// The mocks are described in doc/notes/mockups/e18-10/mocks.mjs and laid out as HTML by html.mjs beside it;
// src/mock-file.mjs makes layers of them. It needs no running web app: the fonts are the @fontsource packages in
// web/node_modules.
import { mocks } from '../../doc/notes/mockups/e18-10/mocks.mjs'
import { htmlOf } from '../../doc/notes/mockups/e18-10/html.mjs'
import { buildMockFile } from './src/mock-file.mjs'

const out = process.argv[2] ?? 'out/import-export.penpot'
await buildMockFile({ name: 'Claudia: import and export', fileKey: 'import-export', mocks: mocks.map(htmlOf), out })
