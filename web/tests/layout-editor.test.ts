import { describe, expect, it } from 'vitest'
import { canBePlaceholder, copySaid, followersSaid, layoutsToChoose, nameRefused, freePurpose, markedSaid, placeholderLabel, placeholderSaid, purposeRefused, slidesCounted, stripLabel, type LayoutInfo } from '~/lib/layout-editor'

const TWO: LayoutInfo = { id: 'l1', name: 'Two lists', purpose: 'Compare two things', origin: 'document', hidden: false, slides: 12 }
const STYLES: any = { 'body-text': { id: 'body-text', name: 'Body text' }, 'plain-box': { id: 'plain-box', name: 'Plain box' }, 'picture-frame': { id: 'picture-frame', name: 'Picture frame' } }
const box = (extra: any = {}): any => ({ id: 'o1', kind: 'text', style: 'plain-box', paragraph: { style: 'body-text', text: 'Click to add text' }, anchor: { kind: 'slide', holder: 'l1', x: 0, y: 0, purpose: 'Left list' }, ...extra })
const picture = (extra: any = {}): any => ({ id: 'o2', kind: 'image', style: 'picture-frame', paragraph: null, ref: null, anchor: { kind: 'slide', holder: 'l1', x: 0, y: 0, purpose: 'Picture' }, ...extra })

describe('the band of the layout editor (E10.27)', () => {
  it('says how many slides follow the layout, who else is here, and that changes reach them all', () => {
    expect(followersSaid(TWO, 1)).toBe('12 slides follow it · 1 other here. Changes apply to all of them.')
    expect(followersSaid(TWO, 0)).toBe('12 slides follow it. Changes apply to all of them.')
    expect(followersSaid({ ...TWO, slides: 1 }, 2)).toBe('1 slide follows it · 2 others here. Changes apply to it.')
    expect(followersSaid({ ...TWO, slides: 0 }, 0)).toBe('No slide follows it yet.')
    expect(followersSaid({ ...TWO, slides: 0 }, 1)).toBe('No slide follows it yet · 1 other here.')
  })
  it('names a built-in layout as built in, in words', () => {
    expect(stripLabel({ ...TWO, name: 'Basic', origin: 'builtin' })).toBe('Basic · built in')
    expect(stripLabel(TWO)).toBe('Two lists')
  })
})

describe('placeholders in words (E10.27, D1542)', () => {
  it('labels a placeholder with its purpose and the style of its words, a picture with its box\'s', () => {
    expect(placeholderLabel(box(), STYLES)).toBe('Left list · Body text')
    expect(placeholderLabel(picture(), STYLES)).toBe('Picture · Picture frame')
  })
  it('says its kind, purpose and hint to a screen reader', () => {
    expect(placeholderSaid(box())).toBe('Text placeholder “Left list”, hint “Click to add text”')
    expect(placeholderSaid(picture())).toBe('Picture placeholder “Picture”')
  })
  it('gives a new placeholder its kind\'s word, numbered when the layout has it', () => {
    expect(freePurpose('text', ['Title'])).toBe('Text')
    expect(freePurpose('text', ['Text', 'text 2'])).toBe('Text 3')
    expect(freePurpose('picture', [])).toBe('Picture')
  })
  it('refuses a purpose another placeholder of the layout has, and an empty one', () => {
    expect(purposeRefused('Left list', ['Left list', 'Title'])).toBe('A layout has one placeholder for each purpose: Left list')
    expect(purposeRefused('  ', [])).toBe('A placeholder needs a purpose label.')
    expect(purposeRefused('Second list', ['Left list'])).toBeNull()
  })
  it('takes a free text box or picture, not a placeholder or a shape', () => {
    expect(canBePlaceholder(box({ anchor: { kind: 'slide', holder: 'l1', x: 0, y: 0 } }))).toBe(true)
    expect(canBePlaceholder(picture({ anchor: { kind: 'slide', holder: 'l1', x: 0, y: 0 } }))).toBe(true)
    expect(canBePlaceholder(box())).toBe(false)
    expect(canBePlaceholder(box({ kind: 'shape', anchor: { kind: 'slide', holder: 'l1', x: 0, y: 0 } }))).toBe(false)
  })
  it('says what Make placeholder did: the words are the hint, a picture was dropped', () => {
    expect(markedSaid(box({ paragraph: { style: 'body-text', text: 'Please quote the source of the claim' } }))).toBe('“Please quote the source of the claim” is its hint now.')
    expect(markedSaid(picture())).toBe('The picture was dropped; its frame stays as the place for a picture.')
  })
})

describe('New layout… (E10.27)', () => {
  const LAYOUTS: LayoutInfo[] = [{ ...TWO, id: 'basic', name: 'Basic', origin: 'builtin' }, TWO]
  it('refuses a name another layout has, whatever the case, and an empty one, in the server\'s words', () => {
    expect(nameRefused('two LISTS', LAYOUTS)).toBe('Another layout has the name two LISTS')
    expect(nameRefused('  ', LAYOUTS)).toBe('A layout needs a name')
    expect(nameRefused('Two lists with picture', LAYOUTS)).toBeNull()
  })
  it('says what the new layout starts as', () => {
    expect(copySaid(TWO)).toBe('Starts as a copy of “Two lists”: its placeholders and the objects on it.')
  })
})

describe('the layout chip (E10.5, mock C)', () => {
  const BASIC: LayoutInfo = { id: 'basic', name: 'Basic', purpose: '', origin: 'builtin', hidden: false, slides: 2 }
  const HIDDEN: LayoutInfo = { id: 'l2', name: 'Old', purpose: '', origin: 'document', hidden: true, slides: 1 }
  it('offers the layouts that are not hidden, in their order, and the one the slide follows even if it is hidden', () => {
    expect(layoutsToChoose([BASIC, HIDDEN, TWO], 'basic').map((l) => l.id)).toEqual(['basic', 'l1'])
    expect(layoutsToChoose([BASIC, HIDDEN, TWO], 'l2').map((l) => l.id)).toEqual(['basic', 'l2', 'l1'])
  })
  it('counts the slides that follow a layout in words', () => {
    expect(slidesCounted(12)).toBe('12 slides')
    expect(slidesCounted(1)).toBe('1 slide')
    expect(slidesCounted(0)).toBe('no slide')
  })
})
