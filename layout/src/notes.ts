/**
 * Why something cannot be printed, or not all of it (D1708): every reason a note of the layout gives, as an English
 * template whose `{name}`s the note's `values` fill in. A client says each in its own words through its catalogue of
 * translations; the type {@link NoteReason} keeps the client's list and this one the same.
 *
 * @module
 */

export const NOTE_REASONS = [
  // an object (`kind: 'object'`)
  'its outline is missing',
  'its outline cannot be read',
  'its picture is missing',
  'its SVG picture cannot be read',
  'its container has not been drawn yet',
  'its table is missing',
  'a floating table is printed in the flow, below its paragraph',
  'charts cannot be printed from a text yet',
  'charts cannot be printed from a presentation yet',
  'the chart has no picture to print',
  // a part of an SVG picture that is not drawn (`partial`)
  'filters (blurs, shadows) are left out',
  'masks are left out',
  'pattern fills are left out',
  'markers (arrowheads) are left out',
  'embedded HTML (foreignObject) is left out',
  'text along a path is left out',
  'some text spacing is simplified',
  'its text is left out: no font to draw it with',
  'pictures linked from outside the file are left out',
  'a picture inside it cannot be read',
  'repeating gradients are drawn as plain ones',
  'some of its style rules are not understood',
  'outlined text is drawn filled',
  'it is nested too deeply to draw completely',
  // words that are not hyphenated (`kind: 'hyphenation'`)
  'there are no hyphenation patterns for {language}',
  'the text has no language set',
  'the presentation has no language set',
  // signs drawn as boxes (`kind: 'signs'`): each once in the order they are read, a space between
  'the font has no letters for {signs}',
  'the font has no letters for {signs} and {more} more',
  // a sheet (`kind: 'sheet'`)
  'there is nothing to print',
  '“{sheet}” has nothing to print',
  '“{sheet}” makes more than {pages} pages; the rest is not printed',
  '“{sheet}” would need less than 10 % to fit the page, so it is printed at 10 % and cut into pages',
  // the pages as a whole
  'the page references did not settle in three passes; some may be one page off',
  'the text round the objects did not settle in six passes; a line may be a page off',
] as const

/** One of {@link NOTE_REASONS}. */
export type NoteReason = (typeof NOTE_REASONS)[number]

/** What fills a reason's `{name}`s. */
export type NoteValues = Readonly<Record<string, string | number>>

/** A reason with its values filled in, in English. */
export function reasonInEnglish(reason: NoteReason, values: NoteValues = {}): string {
  return reason.replace(/\{(\w+)\}/g, (all, name: string) => (name in values ? String(values[name]) : all))
}
