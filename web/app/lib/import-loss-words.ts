// The words for what an import loses (D3242, D3252). The device tells codes; what a person reads of each is here, once, for
// every app and every file format.
import { translate as t } from './i18n'
import type { ImportLoss, ImportLossEffect, ImportLossKind } from './protocol-4.generated'

/** A line of the report. */
export interface LossLine {
  title: string
  /** What happens to it. */
  hint: string
  /** Which ones, in the file's own words. */
  details: string[]
  /** Whether there are more than `details` names. */
  more: boolean
}

/** The words for one, and for several, which may say how many with `{count}`. */
type OneOrMore = () => [one: string, more: string]

interface LossWords extends Partial<Record<ImportLossEffect, OneOrMore>> {
  title: OneOrMore
}

/** What is said of something whose words don't foresee that it is gone, or changed: always true, if not more. */
const HINTS: Record<ImportLossEffect, OneOrMore> = {
  gone: () => [t('It won’t be in the document.'), t('They won’t be in the document.')],
  changed: () => [t('It comes along in another form.'), t('They come along in another form.')],
}

/** `words`, however many there are. */
const always = (words: string): [string, string] => [words, words]

const WORDS: Record<ImportLossKind, LossWords> = {
  comment: {
    title: () => [t('Comment'), t('Comments ({count})')],
    gone: () => [t('What it says won’t be in the document.'), t('What they say won’t be in the document.')],
  },
  'header-or-footer': {
    title: () => [t('Header or footer'), t('Header and footer')],
    gone: () => [t('The line on top or at the bottom of every page.'), t('The lines on top and at the bottom of every page.')],
  },
  macro: {
    title: () => always(t('Macros')),
    gone: () => always(t('claudia doesn’t take programs from a file.')),
  },
  picture: {
    title: () => [t('Picture'), t('Pictures ({count})')],
    gone: () => always(t('claudia doesn’t take pictures from a file yet.')),
  },
  drawing: {
    title: () => [t('Drawing'), t('Drawings ({count})')],
    gone: () => always(t('Lines, arrows and shapes, and diagrams with the words in them.')),
  },
  chart: {
    title: () => [t('Chart'), t('Charts ({count})')],
    gone: () => [t('The chart and the words in it won’t be in the document.'), t('The charts and the words in them won’t be in the document.')],
  },
  'embedded-file': {
    title: () => [t('File inside the file'), t('Files inside the file ({count})')],
    gone: () => [t('Such as a table of another program, and the picture that shows it.'), t('Such as tables of another program, and the pictures that show them.')],
  },
  'digital-signature': {
    title: () => always(t('Digital signature')),
    gone: () => always(t('It vouches for your file, not for the document made of it.')),
  },
  'text-look': {
    title: () => always(t('The look of the words')),
    changed: () => always(t('Bold words, headings and lists come in as plain paragraphs.')),
  },
  'page-layout': {
    title: () => always(t('The layout of the pages')),
    changed: () => always(t('The words come in without page breaks, columns, borders and wide pages.')),
  },
  'tracked-change': {
    title: () => [t('Tracked change'), t('Tracked changes ({count})')],
    changed: () => [t('The text comes in as if it were accepted.'), t('The text comes in as if all were accepted.')],
  },
  table: {
    title: () => [t('Table'), t('Tables ({count})')],
    changed: () => [t('Its words come in as plain text, row by row.'), t('Their words come in as plain text, row by row.')],
  },
  'form-field': {
    title: () => [t('Form field'), t('Form fields ({count})')],
    gone: () => [t('A button or box that only works in another program.'), t('Buttons or boxes that only work in another program.')],
    changed: () => [t('Its words come in as plain text.'), t('Their words come in as plain text.')],
  },
  'text-box': {
    title: () => [t('Text box'), t('Text boxes ({count})')],
    changed: () => [t('Its words come in after the paragraph it belongs to.'), t('Their words come in after the paragraphs they belong to.')],
  },
  link: {
    title: () => [t('Link'), t('Links ({count})')],
    changed: () => [t('Its words come in, but not where it leads.'), t('Their words come in, but not where they lead.')],
  },
  'updating-field': {
    title: () => [t('Text that updates itself'), t('Texts that update themselves ({count})')],
    gone: () => [t('Such as a date or a page number. The file doesn’t say what it reads now.'), t('Such as dates or page numbers. The file doesn’t say what they read now.')],
    changed: () => [t('Such as a date or a table of contents. It comes in as it reads now, and stays so.'), t('Such as dates or a table of contents. They come in as they read now, and stay so.')],
  },
  formula: {
    title: () => [t('Formula'), t('Formulas ({count})')],
    changed: () => [t('It comes in as plain text, such as (a+b)/2. Check that it reads right.'), t('They come in as plain text, such as (a+b)/2. Check that they read right.')],
  },
  symbol: {
    title: () => [t('Sign of a special font'), t('Signs of a special font ({count})')],
    changed: () => [t('claudia doesn’t know this sign. The text has � in its place.'), t('claudia doesn’t know these signs. The text has � in their places.')],
  },
  'hidden-text': {
    title: () => [t('Hidden text'), t('Hidden texts ({count})')],
    changed: () => [t('It comes in, and everyone on the document can read it.'), t('They come in, and everyone on the document can read them.')],
  },
  footnote: {
    title: () => [t('Footnote'), t('Footnotes ({count})')],
    changed: () => [t('Its words come in as plain paragraphs at the end of the text.'), t('Their words come in as plain paragraphs at the end of the text.')],
  },
  'something-unknown': {
    title: () => [t('Something claudia doesn’t know'), t('Things claudia doesn’t know ({count})')],
    changed: () => [t('Its words come in as plain text.'), t('Their words come in as plain text.')],
  },
}

/** The most details the device tells of a loss. */
const MOST_DETAILS = 3

/** What a person reads of `loss`. */
export function lossLine({ kind, effect, count, details }: ImportLoss): LossLine {
  const words = WORDS[kind]
  const which = count === 1 ? 0 : 1
  return {
    title: words.title()[which].replace('{count}', String(count)),
    hint: (words[effect] ?? HINTS[effect])()[which],
    details,
    more: details.length >= MOST_DETAILS && count > details.length,
  }
}
