// What a line of the history says its step did (E18.2, D3109): the device sends what kind of step it was and the words,
// and the window says it in the person's language.
import { translate as t } from '../i18n'
import type { StepDescription, StepWords } from '../protocol-4.generated'

/** What the step did, as it follows its author's name. */
export function stepWords(description: StepDescription): string {
  switch (description.kind) {
    case 'created':
      return t('created the document')
    case 'typed':
      return t('typed “{words}”', { words: shortened(description.words) })
    case 'deleted':
      return t('deleted “{words}”', { words: shortened(description.words) })
    case 'replaced':
      return t('replaced “{deleted}” with “{typed}”', { deleted: shortened(description.deleted), typed: shortened(description.typed) })
    case 'new_paragraph':
      return t('new paragraph')
    case 'joined_paragraphs':
      return t('joined paragraphs')
    case 'merged':
      return t('merged what was written apart')
    case 'changed_page':
      return t('changed the page')
    case 'other':
      return t('changed the document')
  }
}

/** The words, with an ellipsis where there were more. */
const shortened = ({ text, cut }: StepWords) => (cut ? `${text}…` : text)
