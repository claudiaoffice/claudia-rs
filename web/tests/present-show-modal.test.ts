// UX-140: the running presentation said aria-modal but did not hold the focus: Tab left the show for the controls of
// the editor behind it, which nobody could see. It is a <dialog> opened with showModal() now, as Modal.vue is: the
// browser keeps the focus inside and makes the page behind it inert. Esc stays the show's own key.
//
// This reads the component and does not mount it: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const source = readFileSync(new URL('../app/components/PresentShow.vue', import.meta.url), 'utf8')
const template = source.slice(source.indexOf('<template>'), source.lastIndexOf('</template>'))
const script = source.slice(source.indexOf('<script'), source.indexOf('</script>'))
const rootTag = template.match(/<(\w+)\s[^>]*ref="root"[^>]*>/)

describe('the running presentation', () => {
  it('is a dialog element, opened as a modal one', () => {
    expect(rootTag?.[1]).toBe('dialog')
    expect(script).toMatch(/root\.value\?\.showModal\(\)/)
  })

  it('keeps Esc to itself: the dialog does not close on its own', () => {
    expect(rootTag?.[0]).toContain('@cancel.prevent')
  })

  it('does not claim to be modal by an attribute any more (the dialog is)', () => {
    expect(rootTag?.[0]).not.toContain('aria-modal')
    expect(rootTag?.[0]).toContain(':aria-label')
  })
})
