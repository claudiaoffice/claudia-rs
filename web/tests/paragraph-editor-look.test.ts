// UX-101: while a text box or a shape was edited, its words were drawn smaller and paler (12 px in a muted colour,
// whatever the box's style). The editable part of ParagraphEditor had the class `field`, which app.css styles for
// every form field of the app (a label's small grey text): the global rule won over the box's own font and colour.
// Measured in Chromium: the box 15.38 px in ink, the words being edited 12 px at 65 %.
//
// This reads the files and does not mount the component: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { componentSource } from './support/components'

const editor = componentSource('ParagraphEditor')
const appCss = readFileSync(new URL('../app/assets/app.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
const template = editor.slice(editor.indexOf('<template>'), editor.lastIndexOf('</template>'))
const style = editor.slice(editor.indexOf('<style'), editor.lastIndexOf('</style>'))

/** The classes app.css styles for the whole app, by a rule whose selector is that class alone. */
const globalClasses = new Set([...appCss.matchAll(/(?:^|\})\s*\.([\w-]+)\s*\{/g)].map((m) => m[1]!))

describe('the words of a box while they are edited', () => {
  const classes = [...template.matchAll(/class="([^"]+)"/g)].flatMap((m) => m[1]!.split(/\s+/))

  it('wear no class that the whole app styles (a form field\'s small grey text)', () => {
    expect(globalClasses.has('field')).toBe(true) // (the one that did it)
    expect(classes.filter((c) => globalClasses.has(c))).toEqual([])
  })

  // Taiga #890: app.css's `.field` also made the editable part a block (`display: grid`). Without it the part was
  // inline: an empty box's editor was a line with no width (the e2e journeys could not see it to type into), and a
  // press in the box beside the words missed it, so its blur ended the writing.
  it('fill the width of their box, an empty box too, with a list marker standing before the first line', () => {
    expect(style).toMatch(/\.words-field \{[^}]*display: block;/)
    expect(style).toMatch(/\.marker \{[^}]*float: left;/)
  })

  it('take the font and the colour of the box they are in', () => {
    expect(style).toMatch(/\.words-field \{[^}]*font: inherit;/)
    expect(style).toMatch(/\.words-field \{[^}]*color: inherit;/)
  })
})
