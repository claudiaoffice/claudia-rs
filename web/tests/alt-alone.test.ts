// UX-139: letting go of Alt after turning or moving an object with Alt held (no snapping) moved the focus to the menu
// bar, so the next arrow key walked the menus instead of nudging the object.
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { AltAlone } from '../app/lib/alt-alone'

const alt = { key: 'Alt', repeat: false }
const held = { key: 'Alt', repeat: true }

describe('a lone Alt', () => {
  it('pressed and let go goes to the menu bar', () => {
    const a = new AltAlone()
    a.keydown(alt)
    expect(a.keyup(alt)).toBe(true)
  })

  it('does not, when the pointer was pressed while it was held', () => {
    const a = new AltAlone()
    a.keydown(alt)
    a.other()
    expect(a.keyup(alt)).toBe(false)
  })

  it('does not, when it was held through a drag in which the key repeated', () => {
    const a = new AltAlone()
    a.keydown(alt)
    a.other()
    a.keydown(held)
    a.keydown(held)
    expect(a.keyup(alt)).toBe(false)
  })

  it('does not, with another key between', () => {
    const a = new AltAlone()
    a.keydown(alt)
    a.keydown({ key: 'Tab', repeat: false })
    expect(a.keyup(alt)).toBe(false)
  })

  it('goes again the next time it is alone', () => {
    const a = new AltAlone()
    a.keydown(alt)
    a.other()
    a.keyup(alt)
    a.keydown(alt)
    expect(a.keyup(alt)).toBe(true)
  })
})

describe('the menu bar', () => {
  const source = readFileSync(new URL('../app/components/MenuBar.vue', import.meta.url), 'utf8')

  it('hears the pointer and the wheel of the whole page, before anything below can stop them', () => {
    for (const kind of ['pointerdown', 'pointermove', 'wheel'])
      expect(source).toMatch(new RegExp(`window\\.addEventListener\\('${kind}', [^)]*, \\{ capture: true`))
  })
})
