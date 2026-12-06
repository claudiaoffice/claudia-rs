// A picture put into a slide's picture box (E10.27): the page draws it cut to fill the box, prints it so, and puts it
// there with `put_picture`.
import { describe, expect, it } from 'vitest'
import { fillsItsFrame } from '~/lib/objects'
import { printedImages } from '~/lib/print/document'

const picture = (anchor: object, ref: string | null = 'i1') => ({ kind: 'image', ref, anchor: { kind: 'slide', holder: 's1', x: 0, y: 0, ...anchor } })

describe('a picture in a picture box (E10.27)', () => {
  it('fills its frame only in a box that takes a placeholder, and only once it holds a picture', () => {
    expect(fillsItsFrame(picture({ bound_to_placeholder: 'pic' }))).toBe(true)
    expect(fillsItsFrame(picture({}))).toBe(false) // a free picture is shown whole
    expect(fillsItsFrame(picture({ bound_to_placeholder: 'pic' }, null))).toBe(false) // the place of one
    expect(fillsItsFrame({ kind: 'text', ref: null, anchor: { kind: 'slide', bound_to_placeholder: 'title' } })).toBe(false)
  })
  it('hands print the size of each picture, which a filling one is cut from', () => {
    const [info] = printedImages([{ id: 'i1', format: 'png', data: '', width: 20, height: 80 }])
    expect(info).toEqual({ id: 'i1', format: 'png', width: 20, height: 80 })
  })
})
