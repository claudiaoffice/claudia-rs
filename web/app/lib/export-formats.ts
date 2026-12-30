// What the export dialog offers. Another file format of another program is an entry here, and nothing in the dialog changes
// (E18.10). The first one is chosen as the dialog opens.
import { translate as t } from './i18n'
import { FORMAT_WORDS } from './import-formats'
import type { App, FileFormat } from './protocol-4.generated'

/** A kind of file a document can be saved as. */
export interface ExportFormat {
  /** The kind of file, by the name people know. */
  kind: () => string
  /** What its name ends in, without the dot. */
  ending: string
  /** Who writes it: the device, which knows it by this code and says what it can't hold, or the window by itself. */
  writtenBy: { device: FileFormat } | { window: () => Blob }
}

const WRITTEN_BY_THE_DEVICE: readonly (ExportFormat & { app: App })[] = [
  { app: 'composes', kind: FORMAT_WORDS.docx.kind, ending: 'docx', writtenBy: { device: 'docx' } },
  { app: 'composes', kind: FORMAT_WORDS.odt.kind, ending: 'odt', writtenBy: { device: 'odt' } },
]

/** The formats of other programs that a document of `app` can be saved as. */
export function officeFormatsOf(app: App): ExportFormat[] {
  return WRITTEN_BY_THE_DEVICE.filter((format) => format.app === app)
}

/** What the list calls it, such as "Word (.docx)". */
export const formatLabel = ({ kind, ending }: ExportFormat): string => `${kind()} (.${ending})`

/** What is saved of a document called `{name}`, and what stays behind, by its app. */
export const SAVES: Record<App, () => string> = {
  composes: () => t('This saves the text of {name} as it is now. The history, the chat and who wrote what stay in claudia.'),
  computes: () => t('This saves the table {name} as it is now. The history, the chat and who wrote what stay in claudia.'),
  creates: () => t('This saves the slides of {name} as they are now. The history, the chat and who wrote what stay in claudia.'),
}
