// The send button of the chat did nothing on a click; only Enter sent. While the chat box has the caret, the hint
// "Click something in the document…" is shown below it. Pressing the mouse on the button took the caret out of the
// box, the hint went, the form moved down by more than the button's height, and the button came up somewhere else
// than it went down: no click. The button keeps the caret in the box, so nothing moves (and the next message can be
// written at once). Seen in Chromium: the button dropped 39 px on blur and the message stayed unsent.
//
// This reads the component and does not mount it: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const source = readFileSync(new URL('../app/components/SidePanel.vue', import.meta.url), 'utf8')
const template = source.slice(source.indexOf('<template>'), source.indexOf('<style'))
const sendButton = template.match(/<button[^>]*class="send"[^>]*>/)?.[0] ?? ''

describe('the send button of the chat', () => {
  it('is there, and submits the form that sends', () => {
    expect(sendButton).toContain('type="submit"')
    expect(template).toMatch(/<form class="write" @submit\.prevent="send">/)
  })

  it('keeps the caret in the chat box when pressed, so that the hint below does not go and move it away', () => {
    expect(template).toMatch(/v-if="chatFocused"[^>]*class="pick-hint"/)
    expect(sendButton).toContain('@mousedown.prevent')
  })
})
