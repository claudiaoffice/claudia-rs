// The text of a composes window on a device, rendered as markup in Node (D3134): what a screen reader and a click read
// from it. No DOM is mounted (vitest.config.ts); the markup is Vue's server rendering of the component.
import { describe, expect, it } from 'vitest'
import { createSSRApp, reactive } from 'vue'
import { renderToString } from 'vue/server-renderer'
import DeviceTextView from '~/components/device/DeviceTextView.vue'
import type { ComposesWindowState, DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'
import { emptyPeople } from '~/lib/protocol-4/people'
import { emptyPendingSteps } from '~/lib/protocol-4/pending-steps'
import { emptyOtherDevices } from '~/lib/protocol-4/other-devices'
import { clickedPlace, type PieceData } from '~/lib/protocol-4/text-pieces'
import { emptyTextView } from '~/lib/protocol-4/text-view'

const A = 'a000000000000001'
const id = (n: number): [string, number] => [A, n]
/** "¶The quick brown": the break at 0, T at 1 … n at 15. */
const PARAGRAPHS = [{ id: id(0), characters: [...'The quick brown'].map((ch, k) => ({ id: id(1 + k), ch })) }]

async function rendered(told: Partial<ComposesWindowState>): Promise<string> {
  const state: ComposesWindowState = reactive({
    app: 'composes',
    status: 'open',
    error: '',
    doc: 'd',
    me: { id: 1, user: 'Ana', role: 'owner', color: '#e6194b' },
    branch: 'main',
    version: 'v1',
    created: false,
    ...emptyPeople(),
    ...emptyOtherDevices(),
    ...emptyTextView(),
    ...emptyPendingSteps(),
    paragraphs: PARAGRAPHS,
    textReady: true,
    caretAt: 16,
    markAt: 16,
    ...told,
  })
  const session = { state, text: {} } as unknown as DeviceComposesSession
  return renderToString(createSSRApp(DeviceTextView, { session }))
}

/** The `data-*` attributes of the span whose text is `text`, as the browser gives them to `dataset`. */
function dataOf(html: string, text: string): PieceData {
  const span = [...html.matchAll(/<span([^>]*)>([^<]*)<\/span>/g)].find((m) => m[2] === text)
  expect(span, `a span reading ${text}`).toBeDefined()
  const attribute = (name: string) => span![1]!.match(new RegExp(`${name}="([^"]*)"`))?.[1]
  return { at: attribute('data-at'), atEnd: attribute('data-at-end'), previewBefore: attribute('data-preview-before'), previewLength: attribute('data-preview-length') }
}

const OWN_PREVIEW = { id: '~1', user: 'Ana', own_window: true, after: id(4), char_range: { from: id(5), to: id(9) }, text: 'quick red', caret: 9 }

describe('the text of a composes window, as markup (D3134)', () => {
  it('[must not break: E18.3] draws the other window\'s preview in place of its held words, said as held by her, its caret named but hidden from readers', async () => {
    const html = await rendered({
      held: [{ id: '~1', user: 'Ana', own_window: true, after: id(4), char_range: { from: id(5), to: id(9) } }],
      previews: [OWN_PREVIEW],
    })
    expect(html).toContain('aria-description="Held by her in another window"')
    expect(html).toMatch(/data-testid="device-peer-caret"[^>]*><i[^>]*><\/i><b aria-hidden="true"[^>]*>You, in another window<\/b>/)
    expect(dataOf(html, 'quick red')).toEqual({ at: '5', atEnd: '10', previewBefore: '0', previewLength: '9' })
    expect(html).not.toContain('>quick<')
  })

  it('takes a click into the preview to the nearer end of the words it replaces, and one in plain text to its letter', async () => {
    const html = await rendered({ previews: [{ ...OWN_PREVIEW, caret: 5 }] })
    expect(clickedPlace(dataOf(html, ' red'), ' red', 2)).toBe(10) // after the typist's caret, in the second half
    expect(clickedPlace(dataOf(html, 'quick'), 'quick', 1)).toBe(5)
    expect(clickedPlace(dataOf(html, ' brown'), ' brown', 3)).toBe(13)
  })

  it('marks a pending step\'s words, and lists the notes on steps in a polite region', async () => {
    const html = await rendered({
      pendingWords: [{ step: 's', user: 'Ben', char_range: { from: id(11), to: id(15) } }],
      stepNotes: [{ kind: 'waiting', step: 's', user: 'Ben' }],
    })
    expect(html).toMatch(/data-testid="device-pending"[^>]*>brown</)
    expect(html).toContain('aria-description="Waiting for Ben&#39;s words"')
    expect(html).toMatch(/<ul class="note steps" role="status" data-testid="device-step-notes"[^>]*>(<!--\[-->)?<li[^>]*>Your words wait for Ben&#39;s<\/li>/)
  })

  it('says whose selection words are in, with the person\'s name on their caret', async () => {
    const html = await rendered({
      people: [{ id: 7, user: 'Ben', color: '#3cb44b' }],
      places: [{ id: '7', user: 'Ben', own_window: false, caret: { after: id(3) }, selection: { from: id(1), to: id(3) } }],
    })
    expect(html).toContain('aria-description="Selected by Ben"')
    expect(html).toMatch(/<b aria-hidden="true"[^>]*>Ben<\/b>/)
  })
})
