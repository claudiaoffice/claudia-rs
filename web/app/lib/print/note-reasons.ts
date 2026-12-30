// Why something cannot be printed, in the reader's language (D1708). The layout library says each reason as an English
// template with its values (`NOTE_REASONS`); each has its own catalogue entry here, written out so that
// `scripts/extract_i18n.py` finds it. `Record<NoteReason, …>` makes a reason the layout adds and this list lacks a type
// error, and `tests/print-note-reasons.test.ts` checks that the English here is the layout's.
import type { Note, NoteReason, NoteValues } from '@claudia/layout'
import { translate } from '../i18n'

type Say = (msgid: string, vars?: Record<string, string | number>) => string

const SAID: Record<NoteReason, (t: Say, v: NoteValues, name: (tag: string) => string) => string> = {
  'its outline is missing': (t) => t('its outline is missing'),
  'its outline cannot be read': (t) => t('its outline cannot be read'),
  'its picture is missing': (t) => t('its picture is missing'),
  'its SVG picture cannot be read': (t) => t('its SVG picture cannot be read'),
  'its container has not been drawn yet': (t) => t('its container has not been drawn yet'),
  'its table is missing': (t) => t('its table is missing'),
  'a floating table is printed in the flow, below its paragraph': (t) => t('a floating table is printed in the flow, below its paragraph'),
  'charts cannot be printed from a text yet': (t) => t('charts cannot be printed from a text yet'),
  'charts cannot be printed from a presentation yet': (t) => t('charts cannot be printed from a presentation yet'),
  'the chart has no picture to print': (t) => t('the chart has no picture to print'),
  'filters (blurs, shadows) are left out': (t) => t('filters (blurs, shadows) are left out'),
  'masks are left out': (t) => t('masks are left out'),
  'pattern fills are left out': (t) => t('pattern fills are left out'),
  'markers (arrowheads) are left out': (t) => t('markers (arrowheads) are left out'),
  'embedded HTML (foreignObject) is left out': (t) => t('embedded HTML (foreignObject) is left out'),
  'text along a path is left out': (t) => t('text along a path is left out'),
  'some text spacing is simplified': (t) => t('some text spacing is simplified'),
  'its text is left out: no font to draw it with': (t) => t('its text is left out: no font to draw it with'),
  'pictures linked from outside the file are left out': (t) => t('pictures linked from outside the file are left out'),
  'a picture inside it cannot be read': (t) => t('a picture inside it cannot be read'),
  'repeating gradients are drawn as plain ones': (t) => t('repeating gradients are drawn as plain ones'),
  'some of its style rules are not understood': (t) => t('some of its style rules are not understood'),
  'outlined text is drawn filled': (t) => t('outlined text is drawn filled'),
  'it is nested too deeply to draw completely': (t) => t('it is nested too deeply to draw completely'),
  'there are no hyphenation patterns for {language}': (t, v, name) =>
    t('there are no hyphenation patterns for {language}', { ...v, ...(typeof v.language === 'string' ? { language: name(v.language) } : {}) }),
  'the text has no language set': (t) => t('the text has no language set'),
  'the presentation has no language set': (t) => t('the presentation has no language set'),
  'the font has no letters for {signs}': (t, v) => t('the font has no letters for {signs}', { ...v }),
  'the font has no letters for {signs} and {more} more': (t, v) => t('the font has no letters for {signs} and {more} more', { ...v }),
  'there is nothing to print': (t) => t('there is nothing to print'),
  '“{sheet}” has nothing to print': (t, v) => t('“{sheet}” has nothing to print', { ...v }),
  '“{sheet}” makes more than {pages} pages; the rest is not printed': (t, v) => t('“{sheet}” makes more than {pages} pages; the rest is not printed', { ...v }),
  '“{sheet}” would need less than 10 % to fit the page, so it is printed at 10 % and cut into pages': (t, v) =>
    t('“{sheet}” would need less than 10 % to fit the page, so it is printed at 10 % and cut into pages', { ...v }),
  'the page references did not settle in three passes; some may be one page off': (t) => t('the page references did not settle in three passes; some may be one page off'),
  'the text round the objects did not settle in six passes; a line may be a page off': (t) => t('the text round the objects did not settle in six passes; a line may be a page off'),
}

/** The reason of a note in the reader's language (`say`: the translator; the App Language's by default). `name` names
 *  a language its tag stands for ("German" for `de`, E17.7); the tag itself by default. */
export function reasonText(note: Pick<Note, 'reason' | 'values'>, say: Say = translate, name: (tag: string) => string = (tag) => tag): string {
  return note.reason ? SAID[note.reason](say, note.values ?? {}, name) : ''
}

/** The sentence the preview says a note in, in the reader's language (`say` and `name` as for `reasonText`). */
export function noteSentence(note: Note, t: Say = translate, name?: (tag: string) => string): string {
  const reason = reasonText(note, t, name)
  if (note.kind === 'font') return t('“{requested}” is not on this server; the preview and the PDF use {used} for it.', { requested: note.requested ?? '', used: note.used ?? '' })
  if (note.kind === 'hyphenation') return t('Not hyphenated: {reason}.', { reason })
  if (note.kind === 'sheet') return t('Sheet: {reason}.', { reason })
  if (note.kind === 'signs') return t('Some signs can\'t be printed: {reason}. A box stands in their place, and the rest is printed.', { reason })
  if (note.partial) return t('A picture is printed without some of it: {reason}.', { reason })
  return t('An object cannot be printed: {reason}.', { reason })
}
