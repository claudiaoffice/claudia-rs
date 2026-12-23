// The text of a composes window on a device, rendered as markup in Node (D3134): what a screen reader reads of what
// others do. No DOM is mounted (vitest.config.ts); the markup is Vue's server rendering of the editor.
import { describe, expect, it } from 'vitest'
import { createSSRApp } from 'vue'
import { renderToString } from 'vue/server-renderer'
import TextEditor from '~/components/text/TextEditor.vue'
import type { CharId } from '~/lib/protocol-4.generated'
import { DeviceComposesSession, type ComposesWindowState } from '~/lib/protocol-4/device-composes-session'

const id = (n: number): CharId => ['a000000000000001', n]
/** "¶The quick brown": the break at 0, T at 1 … n at 15. */
const TEXT = [{ id: id(0), characters: [...'The quick brown'].map((ch, k) => ({ id: id(1 + k), ch })) }]
const OWN_PREVIEW = { id: '~1', user: 'Ana', own_window: true, after: id(4), char_range: { from: id(5), to: id(9) }, text: 'quick red', caret: 9 }

async function rendered(told: Partial<ComposesWindowState>): Promise<string> {
  const session = new DeviceComposesSession({} as ConstructorParameters<typeof DeviceComposesSession>[0])
  Object.assign(session.device, { status: 'open', me: { id: 1, user: 'Ana', role: 'owner', color: '#e6194b' }, paragraphs: TEXT, textReady: true, caretAt: 16, markAt: 16, ...told })
  return renderToString(createSSRApp(TextEditor, { session, view: 'text', authors: false, active: null, marks: [], glosses: [], pages: null }))
}

describe('the text of a composes window, as markup (D3134)', () => {
  it('[must not break: E18.3] draws a preview in place of the held words, said as held, its caret named but hidden from readers', async () => {
    const html = await rendered({ previews: [OWN_PREVIEW] })
    expect(html).toContain('aria-description="Held by her in another window"')
    expect(html).toMatch(/<b aria-hidden="true"[^>]*>You, in another window<\/b>/)
    expect(html).toMatch(/data-before="0"[^>]*>quick red</)
    expect(html).toMatch(/<span[^>]*data-seg[^>]*\shidden[^>]*>quick</) // still in the page, so that places are counted
  })

  it('marks the words of a step that waits, and whose selection words are in', async () => {
    const html = await rendered({
      people: [{ id: 7, user: 'Ben', color: '#3cb44b' }],
      places: [{ id: '7', user: 'Ben', own_window: false, caret: { after: id(3) }, selection: { from: id(1), to: id(3) } }],
      pendingWords: [{ step: 's', user: 'Ben', char_range: { from: id(11), to: id(15) } }],
    })
    expect(html).toMatch(/theirs-pending[^>]*aria-description="Waiting for Ben&#39;s words"[^>]*>brown</)
    expect(html).toMatch(/theirs-selected[^>]*aria-description="Selected by Ben"[^>]*>The</)
    expect(html).toMatch(/<b aria-hidden="true"[^>]*>Ben<\/b>/)
  })

  it('says that it is busy until the text is loaded', async () => {
    expect(await rendered({ textReady: false })).toContain('aria-busy="true"')
    expect(await rendered({})).toContain('aria-busy="false"')
  })
})
