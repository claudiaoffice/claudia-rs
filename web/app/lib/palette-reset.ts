// Format ▸ Colours… ▸ Reset (E9.21): the colours the document started with, back. The same in the three apps.
import type { ColourRole, PaletteEvent } from './objects'

/** What a reset needs of a session: the palette as the server stated it, and the request to replace it. */
export interface PaletteSession {
  state: { palette: PaletteEvent | null }
  replacePalette(roles: ColourRole[]): Promise<boolean>
}

/** Put the colours the document started with back: a real `replace_palette`, in the history like any edit. The set
 * comes from the server's own `palette` answer, so there is no second copy of the roles to drift; `close` closes the
 * dialog once the server has taken it. */
export async function resetPalette(session: PaletteSession, close: () => void): Promise<void> {
  const started = session.state.palette?.builtin ?? []
  if (started.length && (await session.replacePalette(started))) close()
}
