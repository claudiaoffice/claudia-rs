import { describe, expect, it } from 'vitest'
import { documentToOpen, labelOf } from '~/lib/document-choice'

const thesis = { id: '0000000000000000000000000000000a-1', name: 'Thesis' }
const letter = { id: '0000000000000000000000000000000b-1', name: 'Letter' }
const otherLetter = { id: '0000000000000000000000000000000c-1', name: 'Letter' }
const unnamed = { id: '0000000000000000000000000000000d-1', name: '' }
const documents = [thesis, letter, otherLetter, unnamed]

describe('labelOf', () => {
  it('is the name, or the id of a document without one', () => {
    expect(labelOf(thesis)).toBe('Thesis')
    expect(labelOf(unnamed)).toBe('0000000000000000000000000000000d-1')
    expect(labelOf({ id: 'budget-2027' })).toBe('budget-2027')
  })
})

describe('documentToOpen', () => {
  // Must not break: E18.2. Two documents may have one name: what is opened is the one the person chose, never a guess.
  it('[must not break: E18.2] opens the document chosen from the list, also when another has its name', () => {
    expect(documentToOpen('Letter', otherLetter.id, documents)).toEqual({ id: otherLetter.id })
  })

  it('opens the only document of a name typed by hand', () => {
    expect(documentToOpen(' Thesis ', '', documents)).toEqual({ id: thesis.id })
  })

  it('asks to choose when several documents have the name typed', () => {
    expect(documentToOpen('Letter', '', documents)).toEqual({ error: 'More than one document is called “Letter”. Choose one from the list.' })
  })

  it('lets the name typed since win over the document chosen before', () => {
    expect(documentToOpen('Thesis', letter.id, documents)).toEqual({ id: thesis.id })
  })

  it('takes a document by its id, before a name that reads the same', () => {
    expect(documentToOpen(letter.id, '', [...documents, { id: '0000000000000000000000000000000e-1', name: letter.id }])).toEqual({ id: letter.id })
  })

  it('passes on what the list does not know, such as the id of a document on another device', () => {
    expect(documentToOpen('000000000000000000000000000000ff-1', '', documents)).toEqual({ id: '000000000000000000000000000000ff-1' })
    expect(documentToOpen('Thesis', '', [])).toEqual({ id: 'Thesis' })
  })
})
