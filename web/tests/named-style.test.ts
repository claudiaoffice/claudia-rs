// A cell whose text is the name of a style offers to apply it (E6.33 slice C, D1927): which style a cell's text names,
// as the server's `WorkbookModel.style_named_at` says it.
import { describe, expect, it } from 'vitest'
import { styleNamedBy, type NamedStyle } from '../app/lib/named-style'

const STYLES: Record<string, NamedStyle> = {
  header: { id: 'header', name: 'Header', origin: 'builtin', kind: 'paragraph' },
  revenue: { id: 'revenue', name: 'Revenue', kind: 'paragraph' },
  target: { id: 'target', name: 'Target', origin: 'template', kind: 'paragraph' },
  secret: { id: 'secret', name: 'Secret', hidden: true, kind: 'paragraph' },
  band: { id: 'band', name: 'Band', kind: 'box' },
  rim: { id: 'rim', name: 'Rim', kind: 'outline' },
}
const text = (v: string) => ({ t: 'text' as const, v })

describe('the style a cell names', () => {
  it('is a style a person or a template added, named as style names compare', () => {
    expect(styleNamedBy(text('Revenue'), STYLES, 'body-text')?.id).toBe('revenue')
    expect(styleNamedBy(text('  revenue   '), STYLES, 'body-text')?.id).toBe('revenue')
    expect(styleNamedBy(text('Target'), STYLES, 'body-text')?.id).toBe('target')
  })
  it('is a box style too, which the box of a cell takes (D316), but no outline style', () => {
    expect(styleNamedBy(text('Band'), STYLES, 'body-text')?.id).toBe('band')
    expect(styleNamedBy(text('Rim'), STYLES, 'body-text')).toBeNull()
  })
  it('is none for a built-in or hidden style, one the cell has, a number or nothing', () => {
    for (const words of ['Header', 'Secret', 'Revenue!']) expect(styleNamedBy(text(words), STYLES, 'body-text')).toBeNull()
    expect(styleNamedBy(text('Revenue'), STYLES, 'revenue')).toBeNull()
    expect(styleNamedBy({ t: 'int', v: 12 }, STYLES, 'body-text')).toBeNull()
    expect(styleNamedBy(null, STYLES, 'body-text')).toBeNull()
  })
})
