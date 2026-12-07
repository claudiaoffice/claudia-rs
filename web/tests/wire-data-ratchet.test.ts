// E3.2: `WireData` is data off the wire that no type describes (`any`). Every use is a place where a renamed field on
// the server is found at run time instead of by `nuxt typecheck`, so the uses are counted here and may only go down
// (coding standards §9: a ratchet). When a change takes some away, lower `USES` to the new count in the same change.

import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

/** The uses of `WireData` in `app/` today (2026-12-06: 45 before E3.2, 30 after its first slices, 24 once answers and
 *  events were declared, D2161). */
const USES = 24

const APP = fileURLToPath(new URL('../app', import.meta.url))

function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return sources(path)
    return /\.(ts|vue)$/.test(entry.name) ? [path] : []
  })
}

function uses(): number {
  return sources(APP).reduce((count, path) => count + (readFileSync(path, 'utf8').match(/\bWireData\b/g)?.length ?? 0), 0)
}

describe('untyped wire data (E3.2)', () => {
  it('is used no more often than it was', () => {
    expect(uses(), 'a new use of WireData: type the data instead (protocol.generated.ts, or a type of its own)').toBeLessThanOrEqual(USES)
  })

  it('has its count lowered when uses go away, so they cannot come back', () => {
    expect(uses(), `lower USES in ${import.meta.url.split('/').pop()} to the new count`).toBeGreaterThanOrEqual(USES)
  })
})
