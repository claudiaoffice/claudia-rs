// The one Name & describe… dialog (D1317), the same in all three apps: what the server says about a thing
// (`thing_details`), what the dialog checks before it sends, and what it sends (`name_and_describe`). Pure, so every
// rule has a test (`tests/name-and-describe.test.ts`); the server checks again and has the last word.

import { nameKey, type ThingKind } from './chat-references'
import { MAX_DESCRIPTION, descriptionProblem } from './descriptions'
import { translate as t } from './i18n'
import { nameProblem as rangeNameProblem } from './names'

/** `claudia_core.MAX_THING_NAME`. */
export const MAX_THING_NAME = 60

/** What `thing_details` sends. `name_fixed`: the name is worked out (a heading is called by its words) and is shown
 * locked; `drawn`: it can be marked decorative (a picture, a chart, a shape, a container, a text box). */
export interface ThingDetails {
  id: string
  kind: string
  name: string
  name_fixed: boolean
  description: string
  drawn: boolean
  decorative: boolean
}

/** What the dialog starts from for cells that have no name: a range is not a thing until it has one, so there is no id
 * yet, and the name is required (`name_and_describe_range`). */
export function unnamedRangeDetails(): ThingDetails {
  return { id: '', kind: 'range', name: '', name_fixed: false, description: '', drawn: false, decorative: false }
}

export interface NameAndDescribeForm {
  name: string
  description: string
  decorative: boolean
}

/** The server's answer when it would not take the name: its sentence, which the dialog shows in place. */
export interface Refused {
  refused: string
}

/** The names in use in the document by `nameKey`, each with the kind and the name of what has it. */
export type TakenNames = ReadonlyMap<string, { kind: ThingKind; name: string }>

/** The sentence the server refuses a name with, by the kind of thing that has it (`name_taken` of the models): the same
 * words, so the dialog says as she types what the server would say when she saves. */
const NAME_TAKEN: Record<ThingKind, (name: string) => string> = {
  text: (name) => t('There is already a text box called “{name}”', { name }),
  shape: (name) => t('There is already a shape called “{name}”', { name }),
  image: (name) => t('There is already a picture called “{name}”', { name }),
  chart: (name) => t('There is already a chart called “{name}”', { name }),
  container: (name) => t('There is already a container called “{name}”', { name }),
  table: (name) => t('There is already a table called “{name}”', { name }),
  group: (name) => t('There is already a group called “{name}”', { name }),
  slide: (name) => t('There is already a slide called “{name}”', { name }),
  sheet: (name) => t('There is already a sheet called “{name}”', { name }),
  range: (name) => t('There is already a named range called “{name}”', { name }),
  heading: (name) => t('There is already a heading called “{name}”', { name }),
  item: (name) => t('There is already a list item called “{name}”', { name }),
  paragraph: (name) => t('There is already a paragraph called “{name}”', { name }),
}

/** Who has the name `typed` already, as a sentence; `null` when nobody does or it is the thing's own name. */
function takenProblem(details: ThingDetails, typed: string, taken: TakenNames): string | null {
  const key = nameKey(typed)
  const other = key && key !== nameKey(details.name) ? taken.get(key) : undefined
  return other ? NAME_TAKEN[other.kind](other.name) : null
}

/** What is wrong with each field, as a sentence for the dialog (`null`: nothing). */
export interface NameAndDescribeProblems {
  name: string | null
  description: string | null
}

/** The rule for the name of a thing (`claudia_core.name_problem`): spaces, umlauts and `#` are all fine. */
function thingNameProblem(text: string): string | null {
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f-\u009f]/.test(text)) return t('a name has no control characters')
  const cleaned = text.trim().replace(/\s+/g, ' ')
  if (!cleaned) return t('a name needs some text')
  if (cleaned.length > MAX_THING_NAME) return t('a name has at most {max} characters', { max: MAX_THING_NAME })
  return null
}

/** What is wrong with the name and the description; `taken` are the names in use, so a name somebody has is refused as
 * she types (the server checks again when she saves). */
export function checkNameAndDescribe(details: ThingDetails, form: NameAndDescribeForm, taken: TakenNames = new Map()): NameAndDescribeProblems {
  let name: string | null = null
  if (!details.name_fixed) {
    if (details.id === '') name = rangeNameProblem(form.name.trim())
    else if (form.name.trim() !== details.name) name = thingNameProblem(form.name) // unchanged (also: still none) is fine
    name ??= takenProblem(details, form.name, taken)
  }
  let description: string | null = null
  const problem = descriptionProblem(details.kind === 'image' ? 'image' : 'shape', form.description, form.decorative)
  if (problem === 'empty') description = t('Describe the picture, or tick "Decorative" if it adds nothing a reader would miss.')
  else if (problem === 'too-long') description = t('At most {max} characters.', { max: MAX_DESCRIPTION })
  else if (problem === 'decorative-with-words') description = t('A decoration has no description.')
  return { name, description }
}

/** Did the server refuse, with its own words? */
export function isRefused(answer: unknown): answer is Refused {
  return typeof answer === 'object' && answer !== null && 'refused' in answer
}

/** The parameters of `name_and_describe`: trimmed, and a decoration is sent with no words. */
export function nameAndDescribeParams(id: string, form: NameAndDescribeForm): { id: string; name: string; description: string; decorative: boolean } {
  return { id, name: form.name.trim(), description: form.decorative ? '' : form.description.trim(), decorative: form.decorative }
}
