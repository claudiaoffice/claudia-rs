// A line of the report on what an import or an export loses (D3242): how a loss becomes words. The words themselves are in a
// table for each way, `import-loss-words.ts` and `export-loss-words.ts`, and one component shows both (`LossReport.vue`).
import type { Loss, LossEffect, LossKind } from './protocol-4.generated'

/** A line of the report. */
export interface LossLine {
  title: string
  /** What happens to it. */
  hint: string
  /** Which ones, in the file's or the document's own words. */
  details: string[]
  /** Whether there are more than `details` names. */
  more: boolean
}

/** The words for one, and for several, which may say how many with `{count}`. */
export type OneOrMore = () => [one: string, more: string]

interface LossWords extends Partial<Record<LossEffect, OneOrMore>> {
  title: OneOrMore
}

/** The words of one way: every kind needs an entry, so that the compiler asks for a new one's. */
export interface LossTable {
  kinds: Record<LossKind, LossWords>
  /** What is said of something whose words don't foresee that it is gone, or changed: always true, if not more. */
  hints: Record<LossEffect, OneOrMore>
}

/** What the report says around its lines. */
export interface ReportWords {
  /** The heading over the lines of each effect. */
  heads: Record<LossEffect, string>
  /** That nothing is lost. */
  nothing: string
  /** That nothing but the lines above is lost. */
  rest: string
  line: (loss: Loss) => LossLine
}

/** `words`, however many there are. */
export const always = (words: string): [string, string] => [words, words]

/** The most details the device tells of a loss. */
const MOST_DETAILS = 3

/** What a person reads of `loss` in the words of `table`. */
export function lineOf({ kind, effect, count, details }: Loss, { kinds, hints }: LossTable): LossLine {
  const words = kinds[kind]
  const which = count === 1 ? 0 : 1
  return {
    title: words.title()[which].replace('{count}', String(count)),
    hint: (words[effect] ?? hints[effect])()[which],
    details,
    more: details.length >= MOST_DETAILS && count > details.length,
  }
}
