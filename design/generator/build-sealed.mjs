// Builds sealed.penpot: the recovery key, Lock, passwords, roles and only looking (E18.9), in one file of its own.
//
//   CHROME_PATH=<a Chromium> node build-sealed.mjs out/sealed.penpot
//
// The mocks are drawn in doc/notes/mockups/e18-9/mocks.mjs; src/mock-file.mjs makes layers of them. It needs no
// running web app: the fonts are the @fontsource packages in web/node_modules.
import { mocks } from '../../doc/notes/mockups/e18-9/mocks.mjs'
import { buildMockFile } from './src/mock-file.mjs'

await buildMockFile({ name: 'Claudia: encrypted documents', fileKey: 'sealed', mocks, out: process.argv[2] ?? 'out/sealed.penpot' })
