// The words for what an import loses (D3242, D3252). The device tells codes; what a person reads of each is here, once, for
// every app and every file format.
import { translate as t } from './i18n'
import { always, lineOf, type LossLine, type LossTable, type OneOrMore, type ReportWords } from './loss-lines'
import type { Loss, LossEffect } from './protocol-4.generated'

/** What is said of something whose words don't foresee that it is gone, or changed: always true, if not more. */
const HINTS: Record<LossEffect, OneOrMore> = {
  gone: () => [t('It won’t be in the document.'), t('They won’t be in the document.')],
  changed: () => [t('It comes along in another form.'), t('They come along in another form.')],
}

const WORDS: LossTable['kinds'] = {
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
  'earlier-version': {
    title: () => [t('Earlier version'), t('Earlier versions ({count})')],
    gone: () => always(t('Only the text as it was last saved comes in.')),
  },
  'text-look': {
    title: () => always(t('The look of the words')),
    changed: () => always(t('Bold words, headings and lists come in as plain paragraphs.')),
  },
  'page-layout': {
    title: () => always(t('The layout of the pages')),
    changed: () => always(t('The words come in without page breaks, columns, borders and extra room for the binding.')),
  },
  'various-pages': {
    title: () => always(t('Pages of several kinds')),
    changed: () => always(t('All pages will be alike, as the first one is.')),
  },
  'unusable-page': {
    title: () => always(t('The page')),
    changed: () => always(t('claudia can’t have a page as in this file. It will be changed to A4 upright, with margins of 2.5 cm.')),
  },
  'page-number': {
    title: () => always(t('The page numbers')),
    changed: () => always(t('They will look different: small and in the middle at the bottom of every page, such as 1 / 3.')),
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

/** What a person reads of `loss`. */
export const lossLine = (loss: Loss): LossLine => lineOf(loss, { kinds: WORDS, hints: HINTS })

/** The report of an import. */
export const importReportWords = (): ReportWords => ({
  heads: { gone: t('Won’t come along'), changed: t('Comes along changed') },
  nothing: t('Everything in this file comes along.'),
  rest: t('Everything else comes along.'),
  line: lossLine,
})
