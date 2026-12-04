// A cell whose text is the name of a style offers to apply it (E6.33 slice C, D1887): which style a cell's text names,
// as the server's `WorkbookModel.style_named_at` says it.
import { describe, expect, it } from 'vitest'
import { styleNamedBy, type NamedStyle } from '../app/lib/named-style'

const STYLES: Record<string, NamedStyle> = {
  header: { id: 'header', name: 'Header', origin: 'builtin', kind: 'paragraph' },
  revenue: { id: 'revenue', name: 'Revenue', kind: 'paragraph' },
  target: { id: 'target', name: 'Target', origin: 'template', kind: 'paragraph' },
  secret: { id: 'secret', name: 'Secret', hidden: true, kind: 'paragraph' },
  frame: { id: 'frame', name: 'Frame', kind: 'box' },
}
const text = (v: string) => ({ t: 'text' as const, v })

describe('the style a cell names', () => {
  it('is a style a person or a template added, named as style names compare', () => {
    expect(styleNamedBy(text('Revenue'), STYLES, 'body-text')?.id).toBe('revenue')
    expect(styleNamedBy(text('  revenue   '), STYLES, 'body-text')?.id).toBe('revenue')
    expect(styleNamedBy(text('Target'), STYLES, 'body-text')?.id).toBe('target')
  })
  it('is none for a built-in, hidden or box style, one the cell has, a number or nothing', () => {
    for (const words of ['Header', 'Secret', 'Frame', 'Revenue!']) expect(styleNamedBy(text(words), STYLES, 'body-text')).toBeNull()
    expect(styleNamedBy(text('Revenue'), STYLES, 'revenue')).toBeNull()
    expect(styleNamedBy({ t: 'int', v: 12 }, STYLES, 'body-text')).toBeNull()
    expect(styleNamedBy(null, STYLES, 'body-text')).toBeNull()
  })
})
