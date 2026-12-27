// What the import dialog says of a file by its format and by the app its document will be of. Another format is an entry
// here, and nothing in the dialog changes (E18.10).
import { translate as t } from './i18n'
import type { App, ImportedFormat, OtherFileKind } from './protocol-4.generated'

interface FormatWords {
  /** The kind of file, by the name people know. */
  kind: () => string
  /** That the file `{name}`, whose name says it is one, is none. */
  isNone: () => string
}

export const FORMAT_WORDS: Record<ImportedFormat, FormatWords> = {
  docx: { kind: () => t('Word'), isNone: () => t('{name} is not a Word file.') },
  odt: { kind: () => t('OpenDocument'), isNone: () => t('{name} is not an OpenDocument file.') },
}

/** What becomes of the file, by the app of the new document. */
export const MADE_OF_IT: Record<App, () => string> = {
  composes: () => t('claudia makes a text of it. Your file stays as it is.'),
  computes: () => t('claudia makes a table of it. Your file stays as it is.'),
  creates: () => t('claudia makes slides of it. Your file stays as it is.'),
}

/** What a file is that isn't what its name says. */
export const WITH_ANOTHER_NAME: Record<OtherFileKind, () => string> = {
  picture: () => t('It is a picture with another name.'),
}

/** What this build imports: the endings the file picker offers, and how it is said. The device tells a file by what is in
 *  it, whatever it is called. */
export const IMPORTED_NOW = {
  endings: '.docx,.docm,.dotx,.dotm',
  toChoose: () => t('Word texts, or drop one anywhere on this page.'),
  here: () => t('claudia imports Word texts here.'),
}

/** The size of a file, as the dialog shows it. */
export function fileSize(bytes: number): string {
  const megabytes = bytes / (1024 * 1024)
  return megabytes < 1 ? `${Math.max(1, Math.round(bytes / 1024))} kB` : `${megabytes.toFixed(1).replace(/\.0$/, '')} MB`
}
