// Checks the fonts claudia brings along (D3290): every font and licence that app/lib/print/own-fonts.json pins is in the
// folder the build publishes, with the SHA-256 of its pin, and no other file is there. `npm run build` and `npm run dev`
// run it first, so that no build carries a damaged font or one without its licence. It fetches nothing.
// Usage: node scripts/own-fonts.mjs [the published folder, public by default]
import { createHash } from 'node:crypto'
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

const { fonts } = JSON.parse(readFileSync(new URL('../app/lib/print/own-fonts.json', import.meta.url), 'utf8'))
const published = process.argv[2] ?? fileURLToPath(new URL('../public', import.meta.url))

const pins = new Map(fonts.flatMap((font) => [font, font.licence]).map(({ file, sha256 }) => [file, sha256]))
const folder = join(published, 'fonts')
const there = existsSync(folder) ? readdirSync(folder, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile()) : []
const files = there.map((entry) => `/${relative(published, join(entry.parentPath, entry.name)).split(sep).join('/')}`)

const problems = [
  ...files.filter((file) => !pins.has(file)).map((file) => `${file} has no pin`),
  ...[...pins].flatMap(([file, sha256]) => {
    if (!files.includes(file)) return [`${file} is missing`]
    const got = createHash('sha256').update(readFileSync(join(published, file))).digest('hex')
    return got === sha256 ? [] : [`${file} has SHA-256 ${got}, its pin says ${sha256}`]
  }),
]
if (problems.length) {
  console.error(`claudia's own fonts are not as app/lib/print/own-fonts.json pins them:\n${problems.join('\n')}`)
  process.exit(1)
}
console.log(`claudia's own fonts: ${fonts.map((font) => font.family).join(', ')}, as pinned`)
