// Files for other programs, made by the device of what this window shows (D3256, Taiga #1235): asked for on the window's socket,
// once everything typed is there, and fetched with the token that the answer names.
import type { FetchFile, FileFormat, FileToSave } from '../protocol-4.generated'
import type { MadeFile, OfficeFiles } from '../window-session'
import { Refused } from './framing'
import type { WindowSocket } from './window-socket'

export interface OfficeFilesNeeds {
  /** The socket the window is open on; it throws while there is none. */
  socket: () => WindowSocket
  /** Whether the device has everything typed, once nothing waits any more. */
  allSent: () => Promise<boolean>
  /** Where the device is, for HTTP. */
  origin: () => string
}

export class DeviceOfficeFiles implements OfficeFiles {
  /** Counts what was given up: a file not asked for yet needs none any more. */
  private givenUp = 0

  constructor(private needs: OfficeFilesNeeds) {}

  async make(format: FileFormat): Promise<MadeFile> {
    const before = this.givenUp
    if (!(await this.needs.allSent()) || before !== this.givenUp) return { refused: 'failed' }
    try {
      return { made: await this.needs.socket().request('export_office', { format }) }
    } catch (error) {
      return { refused: error instanceof Refused && error.code === 'not_in_this_build' ? 'not_built' : 'failed' }
    }
  }

  async fetch(made: FileToSave): Promise<Blob | 'forgotten' | 'failed'> {
    const body: FetchFile = { export: made.export }
    try {
      const answer = await fetch(`${this.needs.origin()}/api/exports`, { method: 'POST', body: JSON.stringify(body) })
      if (answer.ok) return await answer.blob()
      return answer.status === 404 ? 'forgotten' : 'failed'
    } catch {
      return 'failed'
    }
  }

  giveUp(): void {
    this.givenUp += 1
    try {
      this.needs.socket().request('cancel_export', {}).catch(() => {})
    } catch {
      // Without its socket the device has forgotten the file already.
    }
  }
}
