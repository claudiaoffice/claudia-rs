// Vitest global setup: fetch the starter fonts and the hyphenation patterns the tests use into layout/.fonts, once,
// each checked by SHA-256 (Selawik, which has no URL of its own, is copied from claudia-fonts' shipped files).
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { BUILTIN, CACHE, hyphenationLock, lock, type StarterFile } from './fonts'

/** The bytes of a starter file: from its URL, or, for one taken out of a release archive (Selawik, D1807), as
 *  claudia-fonts ships it (`python -m claudia_fonts fetch` took it out and checked it). */
async function starterBytes(folder: string, file: StarterFile): Promise<Uint8Array> {
  if (file.url === undefined) return new Uint8Array(readFileSync(join(BUILTIN, folder, file.name)))
  const answer = await fetch(file.url)
  if (!answer.ok) throw new Error(`cannot fetch the test fixture ${file.url}: HTTP ${answer.status}`)
  return new Uint8Array(await answer.arrayBuffer())
}

export default async function setup(): Promise<void> {
  mkdirSync(CACHE, { recursive: true })
  const files: [string, StarterFile][] = [
    ...lock().flatMap((c) => c.files.filter((f) => f.name.endsWith('.ttf')).map((f): [string, StarterFile] => [c.folder, f])),
    ...hyphenationLock().map((f): [string, StarterFile] => ['', f]),
  ]
  for (const [folder, file] of files) {
    const target = join(CACHE, file.name)
    if (existsSync(target) && createHash('sha256').update(readFileSync(target)).digest('hex') === file.sha256) continue
    const bytes = await starterBytes(folder, file)
    const got = createHash('sha256').update(bytes).digest('hex')
    if (got !== file.sha256) throw new Error(`${file.name}: SHA-256 ${got}, the lock file says ${file.sha256}`)
    writeFileSync(target, bytes)
  }
}
