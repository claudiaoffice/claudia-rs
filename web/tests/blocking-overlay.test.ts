// E11.6 (debt review 2026-12-06, Q1): the screen a document shows when its connection is gone, or while it waits for
// an editor, had a light ground written as a literal colour. In dark mode its text follows `--text` to a light colour,
// so the one screen that says what went wrong was light on light. It also named no heading and took no focus, so a
// screen reader heard an alert with no title and the keyboard stayed behind it.
//
// This reads the component and does not mount it: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import { componentSource } from './support/components'

const source = componentSource('DocumentFrame')
const template = source.slice(source.indexOf('<template>'), source.indexOf('<style'))
/** The overlay's stylesheet, which the document frame and the device's composes window share, without its comments. */
const SHARED = '../../assets/document-overlays.css'
const style = readFileSync(new URL('../app/assets/document-overlays.css', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')

/** The declarations of the first rule whose selector is exactly `selector`, as a map of property to value. */
function declarations(selector: string): Map<string, string> {
  const rule = style.split('}').find((block) => block.split('{')[0]!.trim() === selector)
  if (!rule) throw new Error(`no rule for ${selector} in document-overlays.css`)
  const pairs = rule.split('{')[1]!.split(';').map((d) => d.split(/:(.*)/s).map((s) => s.trim()))
  return new Map(pairs.filter((p) => p[0] && p[1]).map((p) => [p[0]!, p[1]!] as [string, string]))
}

/** Each element of the template that is an alert dialog, as its opening tag. */
const alertDialogs = [...template.matchAll(/<div[^>]*role="alertdialog"[^>]*>/g)].map((m) => m[0])

describe('the screen shown when the document cannot be worked on', () => {
  const gone = declarations('.gone')

  it('lies on the page colour of the current scheme, not a light colour written out', () => {
    const ground = gone.get('background') ?? ''
    expect(ground).toContain('var(--page)')
    expect(ground).not.toMatch(/#[0-9a-f]{3,8}\b|\brgba?\(|\bhsla?\(/i)
  })

  it('writes in the text colour of the current scheme', () => {
    expect(gone.get('color')).toBe('var(--text)')
  })

  it('is there twice (waiting, closed), each a modal alert named by its heading and described by its message', () => {
    expect(alertDialogs).toHaveLength(2)
    for (const tag of alertDialogs) {
      expect(tag).toContain('aria-modal="true"')
      const named = tag.match(/aria-labelledby="([^"]+)"/)?.[1]
      const described = tag.match(/aria-describedby="([^"]+)"/)?.[1]
      expect(named, tag).toBeTruthy()
      expect(described, tag).toBeTruthy()
      expect(template).toMatch(new RegExp(`<h2 id="${named}"`))
      expect(template).toMatch(new RegExp(`<p id="${described}"`))
    }
  })

  it('takes the keyboard focus onto its button, so the person is not left behind it', () => {
    const buttons = [...template.matchAll(/<button[^>]*@click="emit\('leave'\)"[^>]*>/g)].map((m) => m[0])
    expect(buttons).toHaveLength(2)
    for (const tag of buttons) expect(tag).toContain('ref="goneAction"')
    expect(source).toMatch(/watch\(\s*\(\) => state\.status[\s\S]*?goneAction\.value\?\.focus\(\)/)
  })
})

describe('the same screen in a composes window on a device', () => {
  const device = componentSource('DeviceComposesWindow')
  const deviceTemplate = device.slice(device.indexOf('<template>'), device.indexOf('<style'))

  it('shares the stylesheet with the document frame rather than copying it', () => {
    for (const component of [source, device]) expect(component).toContain(`<style scoped src="${SHARED}">`)
  })

  it('is a modal alert named by its heading and described by its message, and takes the focus onto its button', () => {
    const tag = deviceTemplate.match(/<div[^>]*role="alertdialog"[^>]*>/)?.[0] ?? ''
    expect(tag).toContain('aria-modal="true"')
    const named = tag.match(/aria-labelledby="([^"]+)"/)?.[1]
    const described = tag.match(/aria-describedby="([^"]+)"/)?.[1]
    expect(deviceTemplate).toMatch(new RegExp(`<h2 id="${named}"`))
    expect(deviceTemplate).toMatch(new RegExp(`<p id="${described}"`))
    expect(deviceTemplate).toMatch(/<button ref="goneAction"[^>]*@click="emit\('leave'\)"/)
    expect(device).toMatch(/watch\(\s*\(\) => state\.status[\s\S]*?goneAction\.value\?\.focus\(\)/)
  })
})
