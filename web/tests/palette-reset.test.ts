import { describe, expect, it, vi } from 'vitest'
import { resetPalette } from '~/lib/palette-reset'

const role = { role: 'accent', colour: '#123456' }

describe('putting the palette back', () => {
  it('replaces it with the colours the document started with, as the server states them, and closes the dialog', async () => {
    const session = { state: { palette: { builtin: [role] } }, replacePalette: vi.fn(async () => true) }
    const close = vi.fn()
    await resetPalette(session as never, close)
    expect(session.replacePalette).toHaveBeenCalledWith([role])
    expect(close).toHaveBeenCalled()
  })

  it('leaves the dialog open when the server refuses, and does nothing without a starting set', async () => {
    const refused = { state: { palette: { builtin: [role] } }, replacePalette: vi.fn(async () => false) }
    const close = vi.fn()
    await resetPalette(refused as never, close)
    expect(close).not.toHaveBeenCalled()
    const none = { state: { palette: null }, replacePalette: vi.fn(async () => true) }
    await resetPalette(none as never, close)
    expect(none.replacePalette).not.toHaveBeenCalled()
    expect(close).not.toHaveBeenCalled()
  })
})
