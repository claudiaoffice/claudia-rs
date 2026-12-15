import { describe, expect, it } from 'vitest'
import { VIEW_COLS } from '~/lib/cells'
import { editorKeyAction, gridKeyAction, type KeyPress } from '~/lib/grid-keys'

const press = (key: string, more: Partial<KeyPress> = {}): KeyPress => ({ key, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, ...more })
const PAGE = 20 // rows a page moves

describe('what a key does in the grid [must not break: E11.9]', () => {
  // The key risk of moving the grid's keys out of SheetGrid: a key moves, selects or edits other than it did.
  it('the arrows move a cell; Shift stretches the selection, Ctrl or Cmd jumps to the edge of the data', () => {
    expect(gridKeyAction(press('ArrowDown'), PAGE)).toEqual({ kind: 'move', rows: 1, cols: 0, extend: false, jump: false })
    expect(gridKeyAction(press('ArrowLeft', { shiftKey: true }), PAGE)).toEqual({ kind: 'move', rows: 0, cols: -1, extend: true, jump: false })
    expect(gridKeyAction(press('ArrowUp', { ctrlKey: true }), PAGE)).toEqual({ kind: 'move', rows: -1, cols: 0, extend: false, jump: true })
    expect(gridKeyAction(press('ArrowRight', { metaKey: true }), PAGE)).toMatchObject({ cols: 1, jump: true })
  })

  it('Tab goes right, Shift+Tab left; Enter edits, Shift+Enter goes up; F2 edits', () => {
    expect(gridKeyAction(press('Tab'), PAGE)).toEqual({ kind: 'move', rows: 0, cols: 1, extend: false, jump: false })
    expect(gridKeyAction(press('Tab', { shiftKey: true }), PAGE)).toMatchObject({ rows: 0, cols: -1, extend: false })
    expect(gridKeyAction(press('Enter'), PAGE)).toEqual({ kind: 'edit' })
    expect(gridKeyAction(press('Enter', { shiftKey: true }), PAGE)).toEqual({ kind: 'move', rows: -1, cols: 0, extend: false, jump: false })
    expect(gridKeyAction(press('F2'), PAGE)).toEqual({ kind: 'edit' })
  })

  it('Page Down and Up move a page, Home goes to the first column; Shift stretches', () => {
    expect(gridKeyAction(press('PageDown'), PAGE)).toEqual({ kind: 'move', rows: PAGE, cols: 0, extend: false, jump: false })
    expect(gridKeyAction(press('PageUp', { shiftKey: true }), PAGE)).toEqual({ kind: 'move', rows: -PAGE, cols: 0, extend: true, jump: false })
    expect(gridKeyAction(press('Home'), PAGE)).toEqual({ kind: 'move', rows: 0, cols: -VIEW_COLS, extend: false, jump: false })
  })

  it('Delete and Backspace clear, Ctrl+A selects all, a character starts typing it', () => {
    expect(gridKeyAction(press('Delete'), PAGE)).toEqual({ kind: 'clear' })
    expect(gridKeyAction(press('Backspace'), PAGE)).toEqual({ kind: 'clear' })
    expect(gridKeyAction(press('a', { ctrlKey: true }), PAGE)).toEqual({ kind: 'selectAll' })
    expect(gridKeyAction(press('A', { metaKey: true }), PAGE)).toEqual({ kind: 'selectAll' })
    expect(gridKeyAction(press('x'), PAGE)).toEqual({ kind: 'type', text: 'x' })
  })

  it('leaves every other key to the browser: a shortcut with Ctrl or Alt, Escape, a function key', () => {
    expect(gridKeyAction(press('c', { ctrlKey: true }), PAGE)).toBeNull()
    expect(gridKeyAction(press('x', { altKey: true }), PAGE)).toBeNull()
    expect(gridKeyAction(press('Escape'), PAGE)).toBeNull()
    expect(gridKeyAction(press('F5'), PAGE)).toBeNull()
  })
})

describe('what a key does in the cell editor', () => {
  it('Enter keeps what was typed and goes down (up with Shift), Tab right (left with Shift), Escape takes it back', () => {
    expect(editorKeyAction(press('Enter'))).toEqual({ kind: 'commit', to: 'down' })
    expect(editorKeyAction(press('Enter', { shiftKey: true }))).toEqual({ kind: 'commit', to: 'up' })
    expect(editorKeyAction(press('Tab'))).toEqual({ kind: 'commit', to: 'right' })
    expect(editorKeyAction(press('Tab', { shiftKey: true }))).toEqual({ kind: 'commit', to: 'left' })
    expect(editorKeyAction(press('Escape'))).toEqual({ kind: 'cancel' })
  })

  it('leaves the other keys to the field', () => {
    expect(editorKeyAction(press('ArrowLeft'))).toBeNull()
    expect(editorKeyAction(press('a'))).toBeNull()
  })
})
