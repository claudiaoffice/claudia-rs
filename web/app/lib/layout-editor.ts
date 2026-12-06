// The rules of the layout editor (E10.27) that need no page: what the band says, how a placeholder is labelled, the
// purpose a new one gets, and the sentences that say what Make placeholder did. The session holds the state and the
// components draw it; these are tested without either (notes/creates-layout-editor-architecture.md, seam 3).
import { translate as t } from './i18n'
import type { SlideObject } from './slide-host'
import type { StyleDef } from './objects'

/** One layout as the server's `layouts` read gives it (E10.4, E10.27). */
export interface LayoutInfo {
  id: string
  name: string
  /** What it is for, in the person's words; `''` when nobody said. */
  purpose: string
  /** `builtin` (shipped with claudia, never changed), `template` or `document`. */
  origin: 'builtin' | 'template' | 'document'
  hidden: boolean
  /** How many slides follow it. */
  slides: number
  /** A provisional layout a change on a slide made, which nobody has named yet (E10.5). */
  to_name?: boolean
  /** The layout a provisional one was copied from; `''` or absent for none. */
  parent?: string
}

/** The kinds of placeholder the panel offers (Chart and Table come when those objects exist on slides). */
export type PlaceholderKind = 'text' | 'list' | 'picture'
export const PLACEHOLDER_KINDS: readonly PlaceholderKind[] = ['text', 'list', 'picture']

export const isBuiltIn = (layout: LayoutInfo | undefined): boolean => layout?.origin === 'builtin'

/** What a placeholder is for ("Title"), or `''` for an object that is not one (D1532). */
export const purposeOf = (o: SlideObject | undefined): string => o?.anchor.purpose ?? ''

/** A free object of a layout that Make placeholder takes: a text box or a picture, not yet a placeholder. */
export const canBePlaceholder = (o: SlideObject | undefined): boolean => !!o && !purposeOf(o) && (o.kind === 'text' || o.kind === 'image')

/** The band's first words: which layout is being edited. */
export const editingSaid = (layout: LayoutInfo): string => t('Editing layout “{name}”', { name: layout.name })

/** The band's second words: how many slides follow the layout, who else is here, and that changes reach them all. */
export function followersSaid(layout: LayoutInfo, others: number): string {
  const here = others === 0 ? '' : others === 1 ? t('1 other here') : t('{n} others here', { n: others })
  if (layout.slides === 0) return [t('No slide follows it yet'), here].filter(Boolean).join(' · ') + '.'
  const slides = layout.slides === 1 ? t('1 slide follows it') : t('{n} slides follow it', { n: layout.slides })
  const changes = layout.slides === 1 ? t('Changes apply to it.') : t('Changes apply to all of them.')
  return [slides, here].filter(Boolean).join(' · ') + '. ' + changes
}

/** How the strip names a layout: a built-in one says so in words, not only by a mark. */
export const stripLabel = (layout: LayoutInfo): string => (isBuiltIn(layout) ? t('{name} · built in', { name: layout.name }) : layout.name)

/** The style a placeholder is labelled with: its words' for text, its box's for a picture. */
function styleOf(o: SlideObject, styles: Record<string, StyleDef>): string {
  const id = o.kind === 'text' ? (o.paragraph?.style ?? o.style) : o.style
  return styles[id]?.name ?? id
}

/** The label drawn on a placeholder in the editor: "Left list · Body text" (purpose and style, in words, not only by
 * dashes or colour). */
export const placeholderLabel = (o: SlideObject, styles: Record<string, StyleDef>): string => t('{purpose} · {style}', { purpose: purposeOf(o), style: styleOf(o, styles) })

/** What a screen reader hears for a placeholder: its kind, its purpose and its hint. */
export function placeholderSaid(o: SlideObject): string {
  if (o.kind === 'image') return t('Picture placeholder “{purpose}”', { purpose: purposeOf(o) })
  const hint = o.paragraph?.text ?? ''
  return hint ? t('Text placeholder “{purpose}”, hint “{hint}”', { purpose: purposeOf(o), hint }) : t('Text placeholder “{purpose}”', { purpose: purposeOf(o) })
}

/** The hint of a placeholder that has no words of its own: a picture's (D1542). */
export const pictureHint = (): string => t('Picture')

/** The purpose a new placeholder of `kind` gets: its kind's word, numbered when the layout has it already ("Text 2"). */
export function freePurpose(kind: PlaceholderKind, taken: readonly string[]): string {
  const word = kind === 'picture' ? t('Picture') : kind === 'list' ? t('List') : t('Text')
  const used = new Set(taken.map((p) => p.toLocaleLowerCase()))
  if (!used.has(word.toLocaleLowerCase())) return word
  for (let n = 2; ; n++) {
    const next = t('{word} {n}', { word, n })
    if (!used.has(next.toLocaleLowerCase())) return next
  }
}

/** Why a purpose cannot be given to a placeholder, or `null`: none, or one another placeholder of the layout has
 * (the server's own sentence, D1532). */
export function purposeRefused(purpose: string, others: readonly string[]): string | null {
  const wanted = purpose.trim()
  if (!wanted) return t('A placeholder needs a purpose label.')
  return others.includes(wanted) ? t('A layout has one placeholder for each purpose: {purpose}', { purpose: wanted }) : null
}

/** What Make placeholder did, in words: a text box's words are its hint now (D1542); a picture was dropped and its
 * frame stays (D1543). */
export function markedSaid(o: SlideObject): string {
  if (o.kind === 'image') return t('The picture was dropped; its frame stays as the place for a picture.')
  const words = o.paragraph?.text ?? ''
  return words ? t('“{words}” is its hint now.', { words }) : t('It is a placeholder now.')
}

/** Why a new layout cannot have this name, or `null`: none, or one another layout has, whatever the case (the
 * server's own rule and words, `Layouts.check_name`). */
export function nameRefused(name: string, layouts: readonly LayoutInfo[]): string | null {
  const wanted = name.trim()
  if (!wanted) return t('A layout needs a name')
  const folded = wanted.toLocaleLowerCase()
  return layouts.some((l) => l.name.toLocaleLowerCase() === folded) ? t('Another layout has the name {name}', { name: wanted }) : null
}

/** What New layout… says it starts from. */
export const copySaid = (layout: LayoutInfo): string => t('Starts as a copy of “{name}”: its placeholders and the objects on it.', { name: layout.name })

/** The layouts the layout chip offers a slide (E10.5, mock C): those not hidden, in their order, and the one the slide
 *  follows even if it is hidden, so that the chip can say what it is. */
export const layoutsToChoose = (layouts: readonly LayoutInfo[], current: string): LayoutInfo[] => layouts.filter((l) => !l.hidden || l.id === current)

/** How many slides follow a layout, in words, as the chip lists it. */
export const slidesCounted = (n: number): string => (n === 0 ? t('no slide') : n === 1 ? t('1 slide') : t('{n} slides', { n }))
