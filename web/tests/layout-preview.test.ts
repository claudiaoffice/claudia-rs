import { describe, expect, it } from 'vitest'
import { afterObjects, outlined, previewSaid, slideSaid, type Preview } from '~/lib/layout-preview'

const box = (id: string, x = 100, y = 200, extra: any = {}): any => ({ id, kind: 'text', w: 480, h: 400, rotation: 0, style: 'plain-box', anchor: { kind: 'slide', holder: 's2', x, y }, ...extra })
const PREVIEW: Preview = {
  layout: 'Two lists',
  slides: [
    { slide: 's1', here: false, changed: [], freed: ['words'], removed: [] },
    { slide: 's2', here: true, changed: [], freed: [], removed: [] },
    { slide: 's3', here: false, changed: [{ id: 'left-s3', x: 300, y: 250, w: 480, h: 400, rotation: 0, style: 'plain-box' }], freed: [], removed: ['right-s3'] },
  ],
}

describe('the preview of an update (E10.5, mock E and F)', () => {
  it('draws a slide after the update from what it is now and what the server says changes', () => {
    const after = afterObjects([box('left-s3'), box('right-s3', 620), box('mine', 10, 10)], PREVIEW.slides[2]!)
    expect(after.map((o) => o.id)).toEqual(['left-s3', 'mine'])
    expect(after[0]!.anchor).toMatchObject({ x: 300, y: 250 })
    expect(after[1]).toEqual(box('mine', 10, 10)) // what does not change is the same object
  })
  it('outlines the frames that change, as they will be', () => {
    expect(outlined(PREVIEW.slides[2]!)).toEqual([{ x: 300, y: 250, w: 480, h: 400 }])
    expect(outlined(PREVIEW.slides[0]!)).toEqual([])
  })
  it('counts what happens in sentences, and says it for each slide for the list', () => {
    expect(previewSaid(PREVIEW)).toEqual([
      '1 slide changes',
      '1 slide keeps its text as a free box',
      '1 empty box is removed',
      '1 slide is the one you changed',
    ])
    expect(slideSaid(PREVIEW.slides[0]!)).toBe('its text stays as a free box')
    expect(slideSaid(PREVIEW.slides[1]!)).toBe('the slide you changed')
    expect(slideSaid(PREVIEW.slides[2]!)).toBe('1 box moves or changes · 1 empty box is removed')
  })
  it('writes the new words of a footer into the slide after (E10.5)', () => {
    const footer = box('footer', 80, 820, { paragraph: { id: 'footer', style: 'body', text: 'Acme 2026', runs: [] } })
    const reached = { slide: 's1', here: false, changed: [{ id: 'footer', x: 80, y: 820, w: 480, h: 400, rotation: 0, style: 'plain-box', text: 'Acme 2027' }], freed: [], removed: [] }
    expect(afterObjects([footer], reached)[0]!.paragraph!.text).toBe('Acme 2027')
  })
  it('leaves a logo of the layout the update takes off out of the slide after, and says so (E10.5)', () => {
    const reached = { slide: 's1', here: false, changed: [], freed: [], removed: [], taken_off: ['logo'] }
    expect(afterObjects([box('logo'), box('mine')], reached).map((o) => o.id)).toEqual(['mine'])
    expect(previewSaid({ layout: 'Branded', slides: [reached] })).toEqual(['1 slide loses an object of its layout'])
    expect(slideSaid(reached)).toBe('1 object of the layout is no longer drawn')
  })
})
