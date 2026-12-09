// UX-69: someone who may only look was not told so when she tried a change (D1432). Now she is told "You can only look
// at this document." when she opens a menu from which its editing entries were left out (once a menu), when she clicks
// an entry greyed for her (aria-disabled, so the click is heard; the menus judge it again and say why), when she opens
// All Styles… or Palette…, and when she drags an object, presses Delete on it or nudges it. A click that only selects
// an object stays quiet (the owner, 2026-12-07).
//
// This reads the components and does not mount them: no test here mounts a component (the e2e journeys do).
import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import type { Facts } from '~/lib/fits/facts'
import { DEFAULT_POLICY } from '~/lib/fits/policy'
import { assembleMenus } from '~/lib/menus/assemble'
import type { AppDef } from '~/lib/menus.generated'

const read = (name: string) => readFileSync(new URL(`../app/components/${name}.vue`, import.meta.url), 'utf8')

describe.each(['MenuBar', 'ContextMenu'])('%s', (name) => {
  const source = read(name)
  const template = source.slice(source.indexOf('<template>'), source.lastIndexOf('</template>'))

  it('greys an entry with aria-disabled, so that a click on it is heard', () => {
    expect(template).not.toMatch(/:disabled="(item|sub)\.disabled"/)
    expect(template).toMatch(/:aria-disabled="item\.disabled \|\| undefined"/)
  })

  it('hands a click on a greyed entry of the menus to the entry, which says why and runs nothing', () => {
    expect(source).toMatch(/if \(item\.disabled\) \{\n\s+if \(item\.id\) \{/)
  })
})

describe('a menu from which entries were left out because the person may only look', () => {
  const APP: AppDef = {
    menus: [
      { id: 'insert', label: 'Insert', sections: [[{ id: 'insert.image', label: 'Image…', fits: 'role: editor or owner', kind: 'page' }]] },
      {
        id: 'format',
        label: 'Format',
        sections: [[{ id: 'format.styles', label: 'All Styles…', fits: 'role: anyone', kind: 'page' }, { id: 'format.rotate', label: 'Rotate Right', fits: 'role: editor or owner', kind: 'page' }]],
      },
      { id: 'view', label: 'View', sections: [[{ id: 'view.zoom', label: 'Zoom', fits: 'role: anyone', kind: 'page' }]] },
    ],
    contexts: [],
    keysOnly: [],
  } as unknown as AppDef
  const run = () => undefined
  const menus = (role: 'viewer' | 'owner', notice: (why: string) => void) =>
    assembleMenus({
      definition: APP,
      handlers: { 'insert.image': { run }, 'format.styles': { run }, 'format.rotate': { run }, 'view.zoom': { run } },
      facts: () => ({ role, client: 'web', ai: true, tools: new Set(), document: {}, selection: [], previewing: false }) as unknown as Facts,
      policy: DEFAULT_POLICY,
      t: (s: string) => s,
      notice,
      locale: 'en',
    })

  it('says why when it is opened: one emptied by it, and one that only lost some entries', () => {
    const said: string[] = []
    const bar = menus('viewer', (why) => said.push(why)).bar
    bar[0]!.told?.()
    bar[1]!.told?.()
    expect(said).toEqual(['You can only look at this document.', 'You can only look at this document.'])
  })

  it('has nothing to say where nothing was left out, or for someone who may change it', () => {
    expect(menus('viewer', () => undefined).bar[2]!.told).toBeUndefined()
    expect(menus('owner', () => undefined).bar.every((m) => !m.told)).toBe(true)
  })
})

describe('the menu bar', () => {
  it('says it once a menu, the first time the menu opens', () => {
    const source = read('MenuBar')
    expect(source).toMatch(/if \(menu\?\.told && !toldOnce\.has\(menu\.label\)\)/)
  })
})

describe('the dialogs and the objects of the three apps', () => {
  it.each(['TextWorkspace', 'SheetWorkspace', 'SlideWorkspace'])('%s: All Styles… and Palette… say it when a viewer opens them', (name) => {
    expect(read(name)).toMatch(/if \(\(open === 'styles' \|\| open === 'colours'\) && readonly\.value\) session\.tellLookOnly\(\)/)
  })

  it.each(['SlideCanvas', 'TextObjectLayer', 'SheetObjectLayer'])('%s: a viewer\'s drag on an object is told (the interaction tells once it is a drag)', (name) => {
    expect(read(name)).toMatch(/tellLookOnly: \(\) => (props\.)?session\.tellLookOnly\(\)/)
  })

  it.each(['TextObjectLayer', 'SheetObjectLayer'])('%s: a viewer\'s press on an object begins the gesture, so that a drag is heard', (name) => {
    const source = read(name)
    expect(source).not.toMatch(/readonly\.value \|\| editing\.value === id\) return/)
    expect(source).not.toMatch(/if \(readonlyHere\(\) \|\| containerEditing\.value === o\.id\) return/)
  })
})

describe('a sentence said again', () => {
  it('is a new toast, not the one already on the screen (move, then resize: both are told)', () => {
    expect(read('DocumentFrame')).toMatch(/<div v-if="state\.notice" :key="state\.notice\.id" class="toast"/)
  })
})
