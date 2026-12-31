// The words for what an export loses (D3242). No text can lose anything in a Word file yet, so a kind has its name and what
// is true of every one; what helps with it comes with the feature that brings it.
import { translate as t } from './i18n'
import { always, lineOf, type LossLine, type LossTable, type OneOrMore, type ReportWords } from './loss-lines'
import type { App, Loss, LossEffect } from './protocol-4.generated'

const HINTS: Record<LossEffect, OneOrMore> = {
  gone: () => [t('It won’t be in the file.'), t('They won’t be in the file.')],
  changed: () => [t('It will be in the file in another form.'), t('They will be in the file in another form.')],
}

const WORDS: LossTable['kinds'] = {
  comment: { title: () => [t('Comment'), t('Comments ({count})')] },
  'header-or-footer': { title: () => [t('Header or footer'), t('Header and footer')] },
  macro: { title: () => always(t('Macros')) },
  picture: { title: () => [t('Picture'), t('Pictures ({count})')] },
  drawing: { title: () => [t('Drawing'), t('Drawings ({count})')] },
  chart: { title: () => [t('Chart'), t('Charts ({count})')] },
  'embedded-file': { title: () => [t('File inside the document'), t('Files inside the document ({count})')] },
  'digital-signature': { title: () => always(t('Digital signature')) },
  'earlier-version': { title: () => [t('Earlier version'), t('Earlier versions ({count})')] },
  'text-look': { title: () => always(t('The look of the words')) },
  'page-layout': { title: () => always(t('The layout of the pages')) },
  'various-pages': { title: () => always(t('Pages of several kinds')) },
  'unusable-page': { title: () => always(t('The page')) },
  'page-number': { title: () => always(t('The page numbers')) },
  'tracked-change': { title: () => [t('Tracked change'), t('Tracked changes ({count})')] },
  table: { title: () => [t('Table'), t('Tables ({count})')] },
  'form-field': { title: () => [t('Form field'), t('Form fields ({count})')] },
  'text-box': { title: () => [t('Text box'), t('Text boxes ({count})')] },
  link: { title: () => [t('Link'), t('Links ({count})')] },
  'updating-field': { title: () => [t('Text that updates itself'), t('Texts that update themselves ({count})')] },
  formula: { title: () => [t('Formula'), t('Formulas ({count})')] },
  symbol: { title: () => [t('Sign of a special font'), t('Signs of a special font ({count})')] },
  'hidden-text': { title: () => [t('Hidden text'), t('Hidden texts ({count})')] },
  footnote: { title: () => [t('Footnote'), t('Footnotes ({count})')] },
  'something-unknown': { title: () => [t('Something this kind of file can’t hold'), t('Things this kind of file can’t hold ({count})')] },
}

const NOTHING_LOST: Record<App, () => string> = {
  composes: () => t('Everything in the text is in the file.'),
  computes: () => t('Everything in the table is in the file.'),
  creates: () => t('Everything in the slides is in the file.'),
}

/** What a person reads of `loss`. */
export const exportLossLine = (loss: Loss): LossLine => lineOf(loss, { kinds: WORDS, hints: HINTS })

/** The report of an export of a document of `app`. */
export const exportReportWords = (app: App): ReportWords => ({
  heads: { gone: t('Won’t be in the file'), changed: t('Will be changed in the file') },
  nothing: NOTHING_LOST[app](),
  rest: t('Everything else is in the file.'),
  line: exportLossLine,
})
