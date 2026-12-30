// Why a file can't be imported, in words, and what helps (Taiga #1237).
import { translate as t } from './i18n'
import { FORMAT_WORDS, IMPORTED_NOW, WITH_ANOTHER_NAME, fileSize, isNamedAsImported } from './import-formats'
import type { ImportProblem } from './import-request'
import type { ImportRefused, OtherFileKind } from './protocol-4.generated'

export interface RefusalWords {
  /** What is wrong, with `{name}` where the file's name goes; one sentence or two. */
  says: string[]
  /** What helps. */
  then: string
  /** Whether the same file may do when it is sent once more. */
  again: boolean
}

type Words = (told: Omit<ImportRefused, 'error'>, name: string) => RefusalWords

const refusal = (says: string, then: string): RefusalWords => ({ says: [says], then, again: false })

const failed: Words = () => ({ says: [t('Something went wrong while claudia was reading {name}.')], then: t('Try it once more.'), again: true })

const WORDS: Record<ImportProblem['error'], Words> = {
  password_protected: () =>
    refusal(t('{name} is protected with a password, and claudia can’t open it.'), t('Save it without the password in the program it comes from, then import it again.')),
  damaged: () =>
    refusal(t('{name} is damaged, and claudia can’t read it.'), t('If another program still opens it, save it there under a new name and import that file.')),
  too_large: () => refusal(t('{name} has more text than claudia can import at once.'), t('Split it into smaller files in the program it comes from.')),
  file_too_large: ({ most_bytes: most }) =>
    refusal(
      most ? t('{name} is too large. claudia imports files of up to {size}.', { size: fileSize(most) }) : t('{name} is too large.'),
      t('Save it with smaller pictures, or split it into smaller files, in the program it comes from.'),
    ),
  not_this_format: ({ named_as: format, looks_like: kind }) => ({
    says: [format ? FORMAT_WORDS[format].isNone() : unknownKind(), ...withAnotherName(kind)],
    then: IMPORTED_NOW.here(),
    again: false,
  }),
  // Of a file called like one that claudia imports, that needs a reason: what it is instead.
  unknown_kind: ({ looks_like: kind }, name) =>
    name.toLowerCase().endsWith('.claudia')
      ? refusal(t('{name} is a claudia document already.'), t('Put it into the folder with your claudia documents. It is then in the list on the front page.'))
      : { says: [unknownKind(), ...(isNamedAsImported(name) ? withAnotherName(kind) : [])], then: IMPORTED_NOW.here(), again: false },
  single_xml_file: ({ save_as: format }) =>
    refusal(
      unknownKind(),
      format ? t('Save it as {ending} in the program it comes from, then import it again.', { ending: FORMAT_WORDS[format].endings[0] }) : IMPORTED_NOW.here(),
    ),
  took_too_long: () => ({ says: [t('Reading {name} took too long, so claudia stopped.')], then: t('Try it once more, or import a smaller file.'), again: true }),
  interrupted: () => ({ says: [t('claudia couldn’t read {name} to the end.')], then: t('Check that claudia is running and that the file is still there.'), again: true }),
  bad_request: failed,
  failed,
}

function withAnotherName(kind?: OtherFileKind | null): string[] {
  return kind ? [WITH_ANOTHER_NAME[kind]()] : []
}

function unknownKind(): string {
  return t('{name} is of a kind that claudia can’t import.')
}

/** What a person reads when the file `name` can't be imported. */
export function refusalWords({ error, ...told }: ImportProblem, name: string): RefusalWords {
  return (WORDS[error] ?? failed)(told, name)
}
