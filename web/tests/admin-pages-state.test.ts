// UX-141: Server settings ▸ Typesetting, Security and AI stayed blank when loading failed and showed nothing while
// they loaded; an administrator was removed with one click on a button that said only "Remove"; Access asked with the
// browser's confirm(); its errors were not said to a screen reader; Typesetting told found from not found by colour only.
//
// This reads the components and does not mount them: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const read = (name: string) => readFileSync(new URL(`../app/components/${name}.vue`, import.meta.url), 'utf8')
const templateOf = (source: string) => source.slice(source.indexOf('<template>'), source.lastIndexOf('</template>'))

const PAGES = ['AdminTypesetting', 'AdminSecurity', 'AdminAi', 'AdminWriting', 'AdminAccessDocuments', 'AdminDocuments', 'AdminFonts', 'AdminTemplates']

describe('every server settings page', () => {
  it.each(PAGES)('%s: says that it loads, and why it could not, in place of its content', (name) => {
    const template = templateOf(read(name))
    expect(template).toMatch(/<AdminPageState v-else :loading="loading" :error="\w+" \/>/)
  })

  it('the busy line is a status and the error an alert', () => {
    const state = templateOf(read('AdminPageState'))
    expect(state).toMatch(/<p class="busy" role="status">\{\{ loading \? t\('Loading…'\) : '' \}\}<\/p>/)
    expect(state).toMatch(/v-if="!loading && error"[^>]*role="alert"/)
  })
})

describe('Access', () => {
  const source = read('AdminAccessDocuments')
  const template = templateOf(source)

  it('asks before an administrator is removed, in a dialog that names them', () => {
    const button = template.match(/<button[^>]*>\{\{ t\('Remove'\) \}\}<\/button>/)?.[0] ?? ''
    expect(button).toContain(":aria-label=\"t('Remove {name}', { name: a.name })\"")
    expect(button).not.toMatch(/@click="remove\(/)
    expect(template).toMatch(/<Modal v-if="toRemove"/)
  })

  it('asks in its own dialog, never with the browser\'s confirm()', () => {
    expect(source).not.toMatch(/\bconfirm\(/)
    expect(template).toMatch(/<Modal v-if="rotating"/)
  })

  it('says each of its errors as an alert', () => {
    const errors = [...template.matchAll(/<p\b[^>]*class="error"[^>]*>/g)].map((m) => m[0])
    expect(errors.length).toBeGreaterThan(3)
    for (const tag of errors) expect(tag, tag).toContain('role="alert"')
  })
})

describe('Typesetting', () => {
  it('says found or not found in words, not by the colour of a dot only', () => {
    const template = templateOf(read('AdminTypesetting'))
    expect(template).toMatch(/<span class="sr-only">\{\{ row\[1\]\?\.ok \? t\('found'\) : t\('not found'\) \}\}<\/span>/)
  })
})
