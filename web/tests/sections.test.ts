import { describe, expect, it } from 'vitest'
import { dropTargets, levelStyle, outlineRows, sectionOf, sectionsOf, stepTarget, type Section } from '~/lib/sections'

// The text of every test, as outline.feature has it (E9.12): b2 stands before the first heading.
const TEXT: [string, string, string][] = [
  ['b1', 'title', 'Field study'],
  ['b2', 'body', 'A note before any heading.'],
  ['b3', 'heading-1', 'Introduction'],
  ['b4', 'body', 'Why gardens.'],
  ['b5', 'heading-1', 'Methods'],
  ['b6', 'heading-2', 'Sites'],
  ['b7', 'body', 'Three gardens.'],
  ['b8', 'heading-2', 'Interviews'],
  ['b9', 'body', 'Twelve people.'],
  ['b10', 'heading-1', 'Results'],
  ['b11', 'body', 'Much grew.'],
]
const LEVELS: Record<string, number> = { title: 0, 'heading-1': 1, 'heading-2': 2 }
const paragraphs = TEXT.map(([id, style, text]) => ({ id, style, text }))
const levelOf = (style: string) => LEVELS[style] ?? null
const sections = sectionsOf(paragraphs, levelOf)
const headings = (list: { heading: string }[]) => list.map((s) => s.heading)

describe('the sections of a text', () => {
  it('are the headings with their last paragraph, a section before the ones inside it; the title starts none', () => {
    expect(sections.map((s) => [s.heading, s.level, s.last, s.text])).toEqual([
      ['b3', 1, 'b4', 'Introduction'],
      ['b5', 1, 'b9', 'Methods'],
      ['b6', 2, 'b7', 'Sites'],
      ['b8', 2, 'b9', 'Interviews'],
      ['b10', 1, 'b11', 'Results'],
    ])
  })

  it('a text without headings has none', () => {
    expect(sectionsOf([{ id: 'b1', style: 'body', text: 'x' }], levelOf)).toEqual([])
  })

  it('the section a paragraph is in is the deepest one around it; before any heading there is none', () => {
    expect(sectionOf(sections, paragraphs, 'b9')).toBe('b8')
    expect(sectionOf(sections, paragraphs, 'b5')).toBe('b5')
    expect(sectionOf(sections, paragraphs, 'b2')).toBeNull()
    expect(sectionOf(sections, paragraphs, 'nope')).toBeNull()
  })
})

describe('the rows of the outline panel', () => {
  it('show every heading indented by level, each saying whether it has headings inside', () => {
    const rows = outlineRows(sections, new Set(), '')
    expect(rows.map((r) => [r.heading, r.depth, r.inside])).toEqual([
      ['b3', 0, 0],
      ['b5', 0, 2],
      ['b6', 1, 0],
      ['b8', 1, 0],
      ['b10', 0, 0],
    ])
    expect(rows.every((r) => !r.folded)).toBe(true)
  })

  it('a folded heading hides the headings inside it and says how many', () => {
    const rows = outlineRows(sections, new Set(['b5']), '')
    expect(headings(rows)).toEqual(['b3', 'b5', 'b10'])
    expect(rows[1]).toMatchObject({ heading: 'b5', folded: true, inside: 2 })
  })

  it('the filter keeps the headings whose words match, with the headings they are inside', () => {
    expect(headings(outlineRows(sections, new Set(), 'VIEW'))).toEqual(['b5', 'b8'])
    expect(headings(outlineRows(sections, new Set(['b5']), 'view'))).toEqual(['b5', 'b8']) // a filter opens what it finds
    expect(outlineRows(sections, new Set(), 'nothing like it')).toEqual([])
  })

  it('a row is indented by its heading level, so a level change shows even where the nesting stays the same', () => {
    const levels: Record<string, number> = { 'heading-1': 1, 'heading-2': 2, 'heading-3': 3 }
    const text = (style: string) => [
      { id: 'a', style: 'heading-1', text: 'A' },
      { id: 'b', style, text: 'B' },
    ]
    const rows = (style: string) => outlineRows(sectionsOf(text(style), (s) => levels[s] ?? null), new Set(), '')
    expect(rows('heading-2').map((r) => [r.depth, r.indent])).toEqual([[0, 0], [1, 1]])
    expect(rows('heading-3').map((r) => [r.depth, r.indent])).toEqual([[0, 0], [1, 2]]) // still inside A, one level deeper
  })
})

describe('where a dragged section may land (D1922)', () => {
  it('before a heading of its level or a higher one, or at the end; where it stands is marked', () => {
    expect(dropTargets(sections, 'b5')).toEqual({ places: ['b3', 'b10', null], here: 'b10' })
    expect(dropTargets(sections, 'b8')).toEqual({ places: ['b3', 'b5', 'b6', 'b10', null], here: 'b10' })
    expect(dropTargets(sections, 'b10')).toEqual({ places: ['b3', 'b5', null], here: null })
  })

  it('a heading that starts no section has no places', () => {
    expect(dropTargets(sections, 'b4')).toEqual({ places: [], here: null })
  })

  it('the keyboard moves a section one place down or up, and not past the ends', () => {
    expect(stepTarget(sections, 'b5', 1)).toBeNull() // past Results: to the end
    expect(stepTarget(sections, 'b5', -1)).toBe('b3')
    expect(stepTarget(sections, 'b3', -1)).toBeUndefined()
    expect(stepTarget(sections, 'b10', 1)).toBeUndefined()
    expect(stepTarget(sections, 'b8', -1)).toBe('b6')
  })
})

describe('promoting and demoting a heading (D1924)', () => {
  const builtIn = (level: number) => (level >= 1 && level <= 6 ? `heading-${level}` : null)

  it('gives the heading the built-in style one level up or down', () => {
    expect(levelStyle(sections, 'b6', -1, builtIn)).toBe('heading-1')
    expect(levelStyle(sections, 'b5', 1, builtIn)).toBe('heading-2')
  })

  it('cannot go above level 1, below the deepest built-in heading, or for a paragraph that is no heading', () => {
    expect(levelStyle(sections, 'b3', -1, builtIn)).toBeNull()
    const deep: Section[] = [{ heading: 'h', level: 6, last: 'h', text: 'Deep' }]
    expect(levelStyle(deep, 'h', 1, builtIn)).toBeNull()
    expect(levelStyle(sections, 'b4', 1, builtIn)).toBeNull()
  })
})

describe('sections that do not match their paragraphs', () => {
  it('a section list is plain data, so a corkboard can use it as well', () => {
    const one: Section = { heading: 'h', level: 1, last: 'h', text: 'H' }
    expect(outlineRows([one], new Set(), '')[0]).toMatchObject({ heading: 'h', text: 'H', depth: 0 })
  })
})
