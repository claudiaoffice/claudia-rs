// The Share window on a claudia device (E18.14, Taiga #1214 and #1215): who is in the document and how they stand, that the file
// isn't encrypted yet, and nothing of what comes with E18.9.
import { readFileSync } from 'node:fs'
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import InviteDialog from '~/components/dialogs/InviteDialog.vue'
import OutScreen from '~/components/document/OutScreen.vue'
import type { RosterEntry } from '~/lib/protocol-4.generated'
import { outWords, type DevicePeople } from '~/lib/protocol-4/invitations'

const NOT_ENCRYPTED = 'The file itself isn’t encrypted yet. Anyone who gets hold of the file can read it, without a password.'
const ANA: RosterEntry = { user: 'Ana', role: 'owner', state: 'user' }

/** Loads what a component asks for as it is mounted, which rendering to words leaves out. */
vi.mock('vue', async (actual) => {
  const vue = await actual<typeof import('vue')>()
  return { ...vue, onMounted: (load: () => unknown) => vue.onServerPrefetch(async () => void (await load())) }
})

// The real one needs a browser; here it shows its title and what is in it.
vi.mock('~/components/ui/Modal.vue', async () => {
  const { h } = await import('vue')
  return { default: { props: ['title'], setup: (props: { title: string }, { slots }: { slots: { default?: () => unknown } }) => () => h('div', [props.title, slots.default?.()] as never) } }
})

const people = (list: RosterEntry[] | null): DevicePeople => ({ list: async () => list, invite: vi.fn(), newCode: vi.fn() })

/** The Share window as `role` sees it, with `list` in the document. */
function shown(list: RosterEntry[] | null, role = 'owner'): Promise<string> {
  const user = role === 'owner' ? 'Ana' : 'Ben'
  return renderToString(createSSRApp(InviteDialog, { invitations: people(list), doc: 'Thesis', document: { id: 'd-1', name: 'Thesis', app: 'composes' }, me: { user, role }, changes: 0 }))
}

describe('the Share window', () => {
  it('[must not break: E18.14] says that the file is not encrypted yet', async () => {
    expect(await shown([ANA])).toContain(NOT_ENCRYPTED)
  })

  it('says how each person stands, and offers a new code to who has not come in', async () => {
    const list: RosterEntry[] = [
      ANA,
      { user: 'Ben', role: 'editor', state: 'invited' },
      { user: 'Carla', role: 'viewer', state: 'user' },
      { user: 'Dan', role: 'editor', state: 'user_code_tried_again' },
    ]
    const html = await shown(list)
    for (const words of ['Ana', 'you', 'invited, hasn’t opened it yet', 'only look', 'someone tried the code again and didn’t get in', 'New code for Ben…']) {
      expect(html).toContain(words)
    }
    expect(html.match(/New code…/g)).toHaveLength(1)
    expect(html).not.toContain('was used on two devices')
  })

  it('says that a code was used twice, and what to do', async () => {
    const html = await shown([ANA, { user: 'Ben', role: 'editor', state: 'code_used_twice' }])
    expect(html).toContain('code used twice, nobody got in')
    expect(html).toContain('One of them may not be Ben’s, so claudia let neither in. Ask Ben about it, then make a new code.')
    expect(html).toContain('New code for Ben…')
  })

  it('lets only an owner invite, and says when the device does not answer', async () => {
    const list: RosterEntry[] = [ANA, { user: 'Ben', role: 'editor', state: 'user' }, { user: 'Carla', role: 'editor', state: 'invited' }]
    const bens = await shown(list, 'editor')
    expect(bens).toContain('Carla')
    for (const owners of ['invite-name', 'New code…']) expect(bens).not.toContain(owners)
    expect(await shown(list)).toContain('invite-name')
    expect(await shown(null)).toContain('The connection to your device was lost.')
  })

  it('offers nothing of what comes with E18.9', async () => {
    const html = await shown([ANA, { user: 'Ben', role: 'editor', state: 'user' }])
    for (const words of ['Remove', 'recovery key', 'password (']) expect(html).not.toContain(words)
  })
})

describe('somebody who is out', () => {
  it('[must not break: E18.14] is told why, can copy the text, and is told whom to ask', async () => {
    const props = { why: 'code_used_twice', name: 'Thesis', invitations: people([ANA]), text: () => 'Hello' } as const
    const html = await renderToString(createSSRApp(OutScreen, props))
    expect(html).toContain('Your code was used twice')
    expect(html).toContain('Copy the text from here, then ask Ana for a new code.')
    for (const way of ['Copy the text', 'Back to the documents']) expect(html).toContain(`>${way}</button>`)
  })

  it('is told each reason in words of its own, also when the owner is not known', () => {
    const titles = (['code_used_twice', 'code_used_by_another', 'code_replaced'] as const).map((why) => outWords(why, 'Thesis', null))
    expect(new Set(titles.map((words) => words.title)).size).toBe(3)
    for (const words of titles) expect(words.says.at(-1)).toContain('then ask for a new code.')
  })
})

it('all of it is said in German too', () => {
  const german = JSON.parse(readFileSync('public/i18n/de.json', 'utf8')) as Record<string, string>
  const files = ['lib/document-form.ts', 'lib/protocol-4/invitations.ts', 'components/dialogs/InviteDialog.vue', 'components/dialogs/OneTimeCode.vue', 'components/start/DocumentForm.vue', 'components/document/TextToCopyScreen.vue']
  for (const file of files) {
    const words = [...readFileSync(`app/${file}`, 'utf8').matchAll(/\bt\('([^']+)'/g)].map((found) => found[1] ?? '')
    expect(words.length, file).toBeGreaterThan(1)
    expect(words.filter((each) => !german[each]), file).toEqual([])
  }
})
