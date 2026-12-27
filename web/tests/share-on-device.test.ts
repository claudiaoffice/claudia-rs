// The Share window on a claudia device (E18.14, Taiga #1215): it says that the file isn't encrypted yet, and offers nothing that
// does nothing there. Inviting comes with Taiga #1214, the rest with E18.9.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import ShareDialog from '~/components/dialogs/ShareDialog.vue'
import type { DocumentWindowSession } from '~/lib/window-session'

const NOT_ENCRYPTED = 'The file itself isn’t encrypted yet. Anyone who gets hold of the file can read it, without a password.'

/** The window as an owner sees it, on a claudia device or on a server. */
function shown(onDevice: boolean): Promise<string> {
  const session = {
    state: { doc: 'a-1', me: { user: 'Ana', role: 'owner' } },
    ...(onDevice ? { builtActions: new Set<string>() } : {}),
  } as unknown as DocumentWindowSession
  const app = createSSRApp(ShareDialog, { session })
  // Nuxt finds these by their names; here they show what is in them.
  app.component('Modal', { setup: (_, { slots }) => () => h('div', slots.default?.()) })
  app.component('TransText', { setup: () => () => h('p') })
  app.component('PasswordInput', { props: ['name'], setup: (props: { name: string }) => () => h('input', { name: props.name }) })
  return renderToString(app)
}

describe('the Share window', () => {
  it('[must not break: E18.14] says on a claudia device that the file is not encrypted yet', async () => {
    expect(await shown(true)).toContain(NOT_ENCRYPTED)
    expect(await shown(false)).not.toContain(NOT_ENCRYPTED)
  })

  it('offers on a claudia device neither what is not built nor a recovery key', async () => {
    for (const words of ['Add person', 'Make a new recovery key', 'share-password']) {
      expect(await shown(true)).not.toContain(words)
      expect(await shown(false)).toContain(words)
    }
  })

  it('says it in German too, and so does the form who is not let in', () => {
    const german = JSON.parse(readFileSync('public/i18n/de.json', 'utf8')) as Record<string, string>
    const form = readFileSync('app/lib/document-form.ts', 'utf8')
    const words = [...form.matchAll(/\bt\('([^']+)'/g)].map((found) => found[1] ?? '')
    expect(words.length).toBeGreaterThan(10)
    expect([NOT_ENCRYPTED, ...words].filter((each) => !german[each])).toEqual([])
  })
})
