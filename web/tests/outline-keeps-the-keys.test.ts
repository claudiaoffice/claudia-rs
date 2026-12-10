// UX-147: a row of the outline took the keyboard back once its move or its new level was done, wherever the keyboard
// was by then. Enter pressed meanwhile (the step waits for the server) had put the caret in the text, and the row took
// it away again: the caret was nowhere. Seen in the @core spec "Choosing a heading in the outline…" on a busy machine.
// The row takes the keyboard back only while it is still in the panel, or nowhere (the menus' rule).
//
// This reads the component and does not mount it: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'

const source = readFileSync(new URL('../app/components/OutlinePanel.vue', import.meta.url), 'utf8')
const body = (name: string) => source.slice(source.indexOf(`async function ${name}(`)).split('\n}\n')[0] ?? ''

describe('a row of the outline after its step is done', () => {
  for (const step of ['move', 'relevel']) {
    it(`takes the keyboard back after ${step} only if nothing else took it meanwhile`, () => {
      expect(body(step)).toContain('takeKeysBack(heading)')
      expect(body(step)).not.toMatch(/\bfocusRow\(/)
    })
  }

  it('asks the menus\' rule whether the keyboard is still in the panel, or nowhere', () => {
    expect(source).toMatch(/shouldGiveFocusBack\(document\.activeElement, root\.value, document\.body\)/)
  })
})
