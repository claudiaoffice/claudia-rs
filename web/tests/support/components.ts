// The web app's components for tests that read their source (CODE-39): they sit in folders by app and purpose, and a
// test names a component by its file name alone, so that moving one to another folder does not break the test.

import { readdirSync, readFileSync } from 'node:fs'
import { basename } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = fileURLToPath(new URL('../../app/components/', import.meta.url))

/** Every component, by file name (`SheetGrid.vue`), with its path. */
export function componentFiles(): Map<string, string> {
  const files = readdirSync(ROOT, { recursive: true, encoding: 'utf8' }).filter((path) => path.endsWith('.vue'))
  const byName = new Map<string, string>()
  for (const path of files) {
    const name = basename(path)
    if (byName.has(name)) throw new Error(`two components are called ${name}: ${byName.get(name)} and ${ROOT}${path}`)
    byName.set(name, ROOT + path)
  }
  return byName
}

/** The source of the component `name` (`SheetGrid` or `SheetGrid.vue`), in whichever folder it is. */
export function componentSource(name: string): string {
  const file = name.endsWith('.vue') ? name : `${name}.vue`
  const path = componentFiles().get(file)
  if (!path) throw new Error(`there is no component ${file}`)
  return readFileSync(path, 'utf8')
}
