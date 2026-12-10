// UX-147: a row of the outline took the keyboard back once its move or its new level was done, wherever the keyboard
// was by then. Enter pressed meanwhile (the step waits for the server) had put the caret in the text, and the row took
// it away again: the caret was nowhere. Seen in the @core spec "Choosing a heading in the outline…" on a busy machine.
import { describe, expect, it } from 'vitest'
import { stepTakesKeysBack } from '../app/lib/sections'

describe('a row of the outline whose step is done', () => {
  const body = {}
  const text = {}
  const row = {}

  it('takes the keyboard back from nowhere: the rows were drawn again', () => {
    expect(stepTakesKeysBack(body, body, undefined, 'b14')).toBe(true)
    expect(stepTakesKeysBack(null, body, undefined, 'b14')).toBe(true)
  })

  it('keeps it when it still has it', () => {
    expect(stepTakesKeysBack(row, body, 'b14', 'b14')).toBe(true)
  })

  it('leaves it in the text, where Enter put the caret meanwhile', () => {
    expect(stepTakesKeysBack(text, body, undefined, 'b14')).toBe(false)
  })

  it('leaves it on another row the person went to meanwhile', () => {
    expect(stepTakesKeysBack(row, body, 'b3', 'b14')).toBe(false)
  })
})
