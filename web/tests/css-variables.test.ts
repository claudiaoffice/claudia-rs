// E11.6 (debt review 2026-12-06, Q2): a `var(--name)` that nothing defines fails without a sound. With no fallback
// the declaration is dropped and the colour or font is inherited; with one, the fallback is used for good and the
// token never applies. Both happened: `--ink-soft` (the muted text of the numbering and contents dialogs was not muted)
// and `--mono` for `--font-mono` (the bundled monospace font never reached the details and notes).
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

const app = new URL('../app/', import.meta.url).pathname

/** Every file under `dir` whose name ends in one of `endings`, as [path relative to app/, text]. */
function files(dir: string, endings: string[]): [string, string][] {
  return readdirSync(join(app, dir), { recursive: true, encoding: 'utf8' })
    .filter((name) => endings.some((ending) => name.endsWith(ending)))
    .map((name) => [join(dir, name), readFileSync(join(app, dir, name), 'utf8')])
}

const sources = [...files('assets', ['.css']), ...files('components', ['.vue']), ...files('lib', ['.ts']), ['app.vue', readFileSync(join(app, 'app.vue'), 'utf8')] as [string, string]]
/** The text without its CSS and HTML comments. An HTML comment is cut at its markers rather than replaced by a
 * pattern, so the text reads the same as the file does. */
const withoutComments = (text: string) =>
  text
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('<!--')
    .map((part, i) => {
      const end = part.indexOf('-->')
      return i === 0 ? part : end < 0 ? '' : part.slice(end + 3)
    })
    .join('')

/** The custom properties something gives a value: in a stylesheet (`--x:`), or from code (`'--x'`, as in
 * `setProperty('--x', …)` or a `:style="{ '--x': … }"` binding). */
const defined = new Set(
  sources.flatMap(([, text]) => [...withoutComments(text).matchAll(/(?:^|[\s{;'"`])--([\w-]+)\s*:|['"`]--([\w-]+)['"`]/gm)].map((m) => m[1] ?? m[2]!)),
)

/** Where a custom property is read with `var(--x…)`, as "file: --x". A name built at run time
 * (`var(--purpose-${kind})`) is left out: only its prefix is written. */
const used = sources.flatMap(([file, text]) => [...withoutComments(text).matchAll(/var\(\s*--([\w-]+)(?![\w-]|\$)/g)].map((m) => ({ file, name: m[1]! })))

describe('custom properties', () => {
  it('finds the tokens and the places that read them', () => {
    expect(defined.has('font-mono')).toBe(true)
    expect(used.length).toBeGreaterThan(500)
  })

  it('are only read where something defines them', () => {
    const undefinedOnes = used.filter((u) => !defined.has(u.name)).map((u) => `${u.file}: --${u.name}`)
    expect([...new Set(undefinedOnes)]).toEqual([])
  })
})
