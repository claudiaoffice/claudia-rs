// Add font… and Add to server… on a line of Fonts… (E3.13 slice k; D1056–D1058; `fonts-9-add-font.svg`): what the check
// says of each file, which files may go where, where they go when nobody chose, when the administrator's sign-in is
// asked, and the licence note a font gets on the server. Pure: AddFontDialog.vue and MoveFontDialog.vue only draw it.
// Nothing here decides who may add to the server: the server does, by the sign-in it is sent (D151, D153).
import type { Axis } from '@claudia/layout'
import { atStart, comesWithWindowsWords, listed, problemWords, screenOnlyWords, type KeepLimits, type KeepProblem, type ServerProblem } from './fonts-in-document'
import { sizeWords } from './sizes'
import { translate as t } from './i18n'

/** Why a file cannot be kept for the font of the line: the document's reasons, or a font of another family. */
export type CheckProblem = Exclude<KeepProblem, 'subsetted'> | 'other-family'

/** Where the files go: kept in the document, or added to the server. */
export type Destination = 'document' | 'server'

/** What `check_font_file` answers for one file. */
export interface FontFileCheck {
  sha256: string
  name: string
  size: number
  family: string | null
  style: string | null
  weight: number | null
  italic: boolean | null
  outlines: 'truetype' | 'cff' | null
  /** Its variation axes (none for a static font): a `wght` axis covers more than one weight. */
  axes: Axis[]
  problem: CheckProblem | null
  /** Why it may not go to the server although the document may keep it (D1806), or `null`. */
  server_problem: ServerProblem | null
  /** Where the server says it may go (a file the document has no room for may still go to the server, D1057). */
  may_go_to: Destination[]
}

/** The line of a file larger than the server lets a document keep (`limits.font`), said without sending it (the
 *  server refuses it as well). */
export function localCheck(name: string, size: number, limits: KeepLimits): FontFileCheck | null {
  if (size <= limits.font) return null
  return { sha256: '', name, size, family: null, style: null, weight: null, italic: null, outlines: null, axes: [], problem: 'too-large', server_problem: null, may_go_to: [] }
}

/** "Segoe UI · Regular · TrueType · 0.9 MB": what the file is, as far as it could be read. */
export function fileDescription(line: FontFileCheck): string {
  const outlines = line.outlines === 'cff' ? t('OpenType (CFF)') : line.outlines === 'truetype' ? t('TrueType') : ''
  return [line.family, line.style, outlines, sizeWords(line.size)].filter(Boolean).join(' · ')
}

/** What the check says of a file: whether it may be kept, in words with a sign; for one it refuses, why and the way
 *  on (`why`, shown as a refusal); for one it accepts, what else to know (`note`, shown like the dialog's other notes). */
export interface Verdict {
  ok: boolean
  words: string
  why: string
  note: string
}

const refused = (words: string, why = ''): Verdict => ({ ok: false, words, why, note: '' })

/** The check's verdict on a file for the font of the line; `limits` are the server's. */
export function checkVerdict(line: FontFileCheck, family: string, limits: KeepLimits): Verdict {
  switch (line.problem) {
    case null:
      return { ok: true, words: t('✓ may be kept'), why: '', note: line.outlines === 'cff' ? atStart(screenOnlyWords()) : '' }
    case 'other-family':
      return refused(
        t('✗ is {other}, not {family}', { other: line.family ?? '', family }),
        t('This line asks for {family}. To use {other} for it, choose Replace… instead; that changes the font of the styles that ask for {family}.', {
          family,
          other: line.family ?? '',
        }),
      )
    case 'forbids-embedding':
      return refused(
        `✗ ${problemWords(line.problem, limits)}`,
        t('Its maker forbids putting it into documents, so neither this document nor the server can use it. {family} stays as it is.', { family }),
      )
    case 'preview-and-print':
      return refused(
        `✗ ${problemWords(line.problem, limits)}`,
        t('Its licence allows preview and print only, so neither this document nor the server can use it. {family} stays as it is.', { family }),
      )
    case 'document-full':
      return refused(`✗ ${problemWords(line.problem, limits)}`, t('It can still be added to the server.'))
    default:
      return refused(`✗ ${problemWords(line.problem, limits)}`)
  }
}

/** A file at least this heavy reads as bold (semi-bold and heavier), as `claudia_opc_io.style_name` has it. */
const BOLD_FROM = 600
/** The four styles a family's files usually come in (and a document's bold and italic text asks for). */
const FOUR_STYLES = [
  { bold: false, italic: false, words: () => t('Regular') },
  { bold: true, italic: false, words: () => t('Bold') },
  { bold: false, italic: true, words: () => t('Italic') },
  { bold: true, italic: true, words: () => t('Bold Italic') },
]

/** The lightest and heaviest weight a file draws: a variable font's `wght` range, else its one weight. */
function weights(line: FontFileCheck): [number, number] {
  const wght = line.axes.find((a) => a.tag === 'wght')
  return wght ? [wght.min, wght.max] : [line.weight ?? 400, line.weight ?? 400]
}

/** Which of the four styles none of the files that can be added is ("Bold and Italic not chosen"); `null` when every
 *  one is there, or no file can be added yet. Only a note: a family may have no italic at all, and nothing is refused. */
export function stylesNotChosen(lines: FontFileCheck[]): string | null {
  const usable = lines.filter((line) => line.may_go_to.length)
  const has = (bold: boolean, italic: boolean) =>
    usable.some((line) => !!line.italic === italic && (bold ? weights(line)[1] >= BOLD_FROM : weights(line)[0] < BOLD_FROM))
  const missing = FOUR_STYLES.filter((style) => !has(style.bold, style.italic)).map((style) => style.words())
  if (!usable.length || !missing.length) return null
  return t('{styles} not chosen', { styles: listed(missing) })
}

/** Why "Add to <server>" cannot be chosen for the files checked so far: they may only be kept in the document, because
 *  Windows or Office supplies them (D1806). `null` while any of them may go to the server, or none is checked yet. */
export function serverRefusal(lines: FontFileCheck[], family: string): string | null {
  const windows = lines.some((line) => line.server_problem === 'comes-with-windows')
  return windows && !addable(lines, 'server').length ? comesWithWindowsWords(family) : null
}

/** The files that go when Add font is pressed, by hash: those the server said may go there. The server checks them
 *  again and adds nothing unless all of them pass. */
export function addable(lines: FontFileCheck[], destination: Destination): string[] {
  return lines.filter((line) => line.may_go_to.includes(destination)).map((line) => line.sha256)
}

/** What the document would keep of the checked files, for "kept inside it (1.8 MB)". */
export function keptSize(lines: FontFileCheck[]): string {
  return sizeWords(lines.filter((line) => line.may_go_to.includes('document')).reduce((sum, line) => sum + line.size, 0))
}

/** Where the files go when nobody chose: to the server only for a tab that is signed in to its settings (D153). */
export function defaultDestination(signedIn: boolean): Destination {
  return signedIn ? 'server' : 'document'
}

/** Whether this page can sign in to the settings of the document's server: only of the server the page came from (the
 *  sign-in is that server's, kept for this tab, D153). */
export function canSignInHere(documentHost: string, pageHost: string): boolean {
  return !documentHost || documentHost === pageHost
}

/** The licence a font gets on the server, in words (the administrator can change it): where it came from, and that
 *  nobody said under which licence. */
export function licenceNote(cameWith: string | null, document: string): string {
  return cameWith
    ? t('Embedded in {file}; licence not stated', { file: cameWith })
    : t('Added to the document “{document}”; licence not stated', { document })
}
