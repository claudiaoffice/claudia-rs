import { describe, expect, it } from 'vitest'
import { offerOf, offerSaid, updateSaid } from '~/lib/layout-offer'
import type { LayoutInfo } from '~/lib/layout-editor'

const TWO: LayoutInfo = { id: 'l1', name: 'Two lists', purpose: 'Compare two things', origin: 'document', hidden: false, slides: 11, to_name: false, parent: '' }
const COPY: LayoutInfo = { id: 'l2', name: 'Two lists 2', purpose: '', origin: 'document', hidden: false, slides: 1, to_name: true, parent: 'l1' }

describe('the offer on a slide (E10.5, mock A)', () => {
  it('is open on a slide that follows a provisional layout nobody named, and names the layout it came from', () => {
    const offer = offerOf([TWO, COPY], 'l2')
    expect(offer).toEqual({ provisional: COPY, parent: TWO, slides: 12 })
    // a colleague added a slide after the changed one: it follows the provisional layout, and the update takes it along
    expect(offerOf([TWO, { ...COPY, slides: 2 }], 'l2')?.slides).toBe(13)
  })
  it('is not open on a slide that follows an ordinary layout, a named one, or one whose parent is gone', () => {
    expect(offerOf([TWO, COPY], 'l1')).toBeNull()
    expect(offerOf([TWO, { ...COPY, to_name: false }], 'l2')).toBeNull()
    expect(offerOf([COPY], 'l2')).toBeNull()
    expect(offerOf([TWO, { ...COPY, parent: undefined } as never], 'l2')).toBeNull() // an older server says no parent
  })
  it('says what happened and how many slides an update reaches, counting this one', () => {
    const offer = offerOf([TWO, COPY], 'l2')!
    expect(offerSaid(offer)).toBe('You changed this slide’s layout. This slide and 11 others follow “Two lists”.')
    expect(updateSaid(offer)).toBe('Update layout · 12 slides instead')
    const alone = offerOf([{ ...TWO, slides: 0 }, COPY], 'l2')!
    expect(offerSaid(alone)).toBe('You changed this slide’s layout. Only this slide follows “Two lists”.')
    expect(updateSaid(alone)).toBe('Update layout · 1 slide instead')
  })
})
