// Writes src/menus.json from the web UI's menu definition: node menus.mjs
import { writeFileSync } from 'node:fs'
import { DEFINITIONS, KEYS } from '../../web/app/lib/menus.generated.ts'

const apps = Object.fromEntries(Object.entries(DEFINITIONS).map(([app, { menus }]) => [app, menus]))
writeFileSync(new URL('src/menus.json', import.meta.url), JSON.stringify({ apps, keys: KEYS }, null, 1) + '\n')
