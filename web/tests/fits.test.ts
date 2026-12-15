// Whether a menu entry fits (D1600–D1606, D1642, D1650): its rule, read from the workbook's words (D1646), judged
// against what is true now. Plain data in, a verdict out: the seam agreed for slice 3 of the menu work.
import { describe, expect, it } from 'vitest'
import { judge, type Verdict } from '~/lib/fits/judge'
import { DEFAULT_POLICY, policyFromAddress } from '~/lib/fits/policy'
import { describeRule, parseRule } from '~/lib/fits/rule'
import type { Facts, Thing } from '~/lib/fits/facts'
import { DEFINITIONS, type PlacedDef } from '~/lib/menus.generated'

/** Every rule of the definition, by app: its menus, context menus and keys without entry. */
const RULES = Object.fromEntries(
  Object.entries(DEFINITIONS).map(([app, def]) => {
    const entries = (placed: PlacedDef) => ('items' in placed ? placed.items : [placed])
    const rules = new Set<string>()
    for (const menu of [...def.menus, ...def.contexts]) for (const section of menu.sections) for (const placed of section) for (const e of entries(placed)) rules.add(e.fits)
    for (const e of def.keysOnly) rules.add(e.fits)
    return [app, rules]
  }),
)

const t = (msgid: string, vars: Record<string, string | number> = {}) => msgid.replace(/\{(\w+)\}/g, (_, name: string) => String(vars[name] ?? `{${name}}`))

const caret: Thing = { kind: 'text', range: false, listItem: false }
const words: Thing = { kind: 'text', range: true, listItem: false }
const turning: Thing = { kind: 'object', holdsText: true, canTurn: true, onGrid: false }
const chart: Thing = { kind: 'object', holdsText: false, canTurn: false, onGrid: false }

function facts(over: Partial<Facts> = {}): Facts {
  return {
    role: 'owner',
    client: 'web',
    ai: true,
    tools: new Set(['latex', 'mermaid', 'typst']),
    document: { undo: false, redo: false, references: false, randomNumbers: false, backPlace: false, slides: 1, slideHere: 0, objectsHere: 0 },
    selection: [],
    ...over,
  }
}

function verdict(rule: string, over: Partial<Facts> = {}, policy = DEFAULT_POLICY, id = 'edit.copy', own = {}): Verdict {
  return judge(parseRule(rule), facts(over), policy, id, t, own)
}

describe('a rule, in the workbook’s words (D1601, D1646)', () => {
  it('is its conditions joined by "·", each with its reason', () => {
    const rule = parseRule('role: editor or owner · selection: something')
    expect(rule.map((c) => [c.reason, c.words])).toEqual([
      ['role', 'role: editor or owner'],
      ['selection', 'selection: something'],
    ])
  })

  it('refuses words it does not know, rather than hiding an entry', () => {
    expect(() => parseRule('role: editor or owner · selection: a unicorn')).toThrow(/selection: a unicorn/)
    expect(() => parseRule('')).toThrow()
  })

  it('reads every rule of the definition, in every app and every place', () => {
    for (const [app, rules] of Object.entries(RULES)) {
      expect(rules.size).toBeGreaterThan(10)
      for (const rule of rules) expect(() => parseRule(rule), `${app}: ${rule}`).not.toThrow()
    }
  })
})

describe('judging an entry', () => {
  it('offers an entry whose conditions all hold', () => {
    expect(verdict('role: editor or owner · selection: something', { selection: [words] })).toEqual({ shown: true, enabled: true })
  })

  it('hides what does not fit by default, and says why (D1606, D1650)', () => {
    expect(verdict('role: owner', { role: 'viewer' })).toEqual({ shown: false, enabled: false, reason: 'role', why: 'Only an owner can do this.' })
  })

  it('greys instead when the trial sets the reason to grey', () => {
    const policy = policyFromAddress('?fits=role:grey')
    expect(verdict('role: owner', { role: 'editor' }, policy)).toMatchObject({ shown: true, enabled: false, reason: 'role' })
    expect(verdict('selection: something', {}, policy)).toMatchObject({ shown: false, reason: 'selection' })
  })

  it('lets an entry’s own setting beat its reason’s (D1606, D1653)', () => {
    const keep = policyFromAddress('?fits-entry=edit.undo:grey,edit.copy:hide&fits=document:hide,role:grey')
    expect(verdict('document: something to undo', {}, keep, 'edit.undo')).toMatchObject({ shown: true, enabled: false })
    expect(verdict('role: owner', { role: 'viewer' }, keep, 'edit.copy')).toMatchObject({ shown: false })
  })

  it('names who you are before what is selected (D1642)', () => {
    const v = verdict('role: editor or owner · selection: something', { role: 'viewer' })
    expect([v.reason, v.why]).toEqual(['role', 'You can only look at this document.'])
  })

  it('takes an entry’s own sentence for its reason, and the condition’s for the others (D1650)', () => {
    const own = { role: 'Only editors and owners can copy from this document.' }
    expect(verdict('role: editor or owner · selection: something', { role: 'viewer' }, DEFAULT_POLICY, 'edit.copy', own).why).toBe(own.role)
    expect(verdict('role: editor or owner · selection: something', {}, DEFAULT_POLICY, 'edit.copy', own).why).toBe('Select something first.')
  })

  it('needs every selected thing to fit (D1601)', () => {
    const rule = 'selection: an object that can turn'
    expect(verdict(rule, { selection: [turning] }).enabled).toBe(true)
    expect(verdict(rule, { selection: [turning, chart] }).enabled).toBe(false)
  })

  it('turns, writes in and releases from the grid one object only: several are grouped first (D1745)', () => {
    const words: Thing = { ...turning, holdsText: true, onGrid: true }
    for (const rule of ['selection: an object that can turn', 'selection: an object that holds text', 'selection: an object on the grid']) {
      expect(verdict(rule, { selection: [words] }).enabled).toBe(true)
      expect(verdict(rule, { selection: [words, words] }).enabled).toBe(false)
    }
    expect(verdict('selection: an object that can turn', { selection: [turning, turning] }).why).toBe('Select one object that can turn first.')
  })

  it('offers Group for two or more objects and Ungroup for one group (D1747)', () => {
    const group: Thing = { ...turning, group: true }
    expect(verdict('selection: two or more objects', { selection: [turning] }).enabled).toBe(false)
    expect(verdict('selection: two or more objects', { selection: [turning, group] }).enabled).toBe(true)
    expect(verdict('selection: two or more objects', { selection: [turning] }).why).toBe('Select two or more objects first.')
    expect(verdict('selection: an object group', { selection: [group] }).enabled).toBe(true)
    expect(verdict('selection: an object group', { selection: [turning] }).why).toBe('Select a group first.')
    expect(verdict('selection: an object group', { selection: [group, group] }).enabled).toBe(false)
  })

  it('opens the Objects here list for one object (D1744)', () => {
    expect(verdict('selection: an object', { selection: [turning] }).enabled).toBe(true)
    expect(verdict('selection: an object', { selection: [turning, turning] }).why).toBe('Select one object first.')
    expect(verdict('selection: an object', { selection: [] }).enabled).toBe(false)
  })

  it('arranges several objects together (D1745)', () => {
    const notInFront: Thing = { ...turning, front: false, back: true }
    expect(verdict('selection: an object with something in front of it', { selection: [notInFront, notInFront] }).enabled).toBe(true)
  })

  it('offers Bring to front only for what has something in front of it, Send to back for what has something behind it (D1600, D1741)', () => {
    const front: Thing = { ...turning, front: true, back: false }
    const middle: Thing = { ...turning, front: false, back: false }
    const back: Thing = { ...turning, front: false, back: true }
    const inFront = 'selection: an object with something in front of it'
    const behind = 'selection: an object with something behind it'
    expect([front, middle, back].map((x) => verdict(inFront, { selection: [x] }).enabled)).toEqual([false, true, true])
    expect([front, middle, back].map((x) => verdict(behind, { selection: [x] }).enabled)).toEqual([true, true, false])
    expect(verdict(inFront, { selection: [] }).why).toBe('Select an object with something in front of it first.')
    expect(verdict(behind, { selection: [] }).why).toBe('Select an object with something behind it first.')
  })

  it('counts a caret in text as text, but not as something selected', () => {
    expect(verdict('selection: text', { selection: [caret] }).enabled).toBe(true)
    expect(verdict('selection: something', { selection: [caret] }).enabled).toBe(false)
    expect(verdict('selection: a list item', { selection: [{ ...caret, listItem: true }] }).enabled).toBe(true)
  })

  it('lets a style be for the cursor’s paragraph as well as for something selected (D1654)', () => {
    const rule = 'selection: something, or the cursor in a text'
    expect(verdict(rule, { selection: [caret] }).enabled).toBe(true)
    expect(verdict(rule, { selection: [{ kind: 'cells' }] }).enabled).toBe(true)
    expect(verdict(rule, { selection: [] })).toMatchObject({ enabled: false, why: 'Select something first.' })
  })

  it('counts the words of a selected text box, and as a list item where they are one', () => {
    const box: Thing = { kind: 'object', holdsText: true, canTurn: true, onGrid: false, listItem: false }
    expect(verdict('selection: text', { selection: [box] }).enabled).toBe(true)
    expect(verdict('selection: text', { selection: [chart] }).enabled).toBe(false)
    expect(verdict('selection: a list item', { selection: [box] }).enabled).toBe(false)
    expect(verdict('selection: a list item', { selection: [{ ...box, listItem: true }] }).enabled).toBe(true)
  })

  it('asks the server, the client and the ai what they can do', () => {
    expect(verdict('server: has the tool for LaTeX', { tools: new Set(['mermaid']) })).toMatchObject({ enabled: false, reason: 'server', why: 'This server has no LaTeX set up.' })
    expect(verdict('client: desktop only', { client: 'web' })).toMatchObject({ enabled: false, reason: 'client' })
    expect(verdict('client: desktop only', { client: 'desktop' }).enabled).toBe(true)
    expect(verdict('ai: the ai can really answer', { ai: false })).toMatchObject({ enabled: false, reason: 'ai' })
  })

  it('reads the document: undo, redo, references, random numbers, a place to go back to, slides', () => {
    const doc = { undo: true, redo: false, references: true, randomNumbers: false, backPlace: true, slides: 2, slideHere: 0, objectsHere: 3 }
    expect(verdict('document: something to undo', { document: doc }).enabled).toBe(true)
    expect(verdict('document: something to redo', { document: doc }).enabled).toBe(false)
    expect(verdict('document: has something to refer to · document: a place to go back to', { document: doc }).enabled).toBe(true)
    expect(verdict('document: has more than one slide', { document: { ...doc, slides: 1 } }).enabled).toBe(false)
    expect(verdict('document: has objects here', { document: doc }).enabled).toBe(true)
    expect(verdict('document: has objects here', { document: { ...doc, objectsHere: 0 } }).why).toBe('There are no objects here.')
  })

  it('knows where the slide shown is: Move Slide is not offered where it would change nothing (E10.1, D2222)', () => {
    const doc = { undo: false, redo: false, references: false, randomNumbers: false, backPlace: false, slides: 3, slideHere: 0, objectsHere: 0 }
    const first = 'document: the slide you are on is not the first'
    const last = 'document: the slide you are on is not the last'
    expect(verdict(first, { document: doc })).toMatchObject({ enabled: false, reason: 'document', why: 'This is the first slide already.' })
    expect(verdict(last, { document: doc }).enabled).toBe(true)
    expect(verdict(first, { document: { ...doc, slideHere: 2 } }).enabled).toBe(true)
    expect(verdict(last, { document: { ...doc, slideHere: 2 } })).toMatchObject({ enabled: false, why: 'This is the last slide already.' })
    expect(verdict(last, { document: { ...doc, slideHere: -1 } }).enabled).toBe(false) // no slide shown
  })
})

describe('the trial’s setting in the page’s address (D1606, D1647)', () => {
  it('starts every reason at hide, and ignores what it does not know', () => {
    expect(policyFromAddress('')).toEqual(DEFAULT_POLICY)
    expect(policyFromAddress('?fits-entry=edit.undo:show').byEntry).toEqual({}) // grey or hide only (D1653)
    expect(policyFromAddress('?fits=role:grey,nonsense:grey,ai:sideways')).toEqual({
      ...DEFAULT_POLICY,
      byReason: { ...DEFAULT_POLICY.byReason, role: 'grey' },
    })
  })
})

describe('a rule in plain words, for Preferences ▸ Shortcuts (D1604)', () => {
  it('says who first, then when', () => {
    expect(describeRule(parseRule('role: anyone'), t)).toBe('everyone')
    expect(describeRule(parseRule('role: owner'), t)).toBe('owners')
    expect(describeRule(parseRule('role: editor or owner · document: something to undo'), t)).toBe('editors and owners, when there is something to undo')
    expect(describeRule(parseRule('role: editor or owner · server: has the tool for LaTeX'), t)).toBe('editors and owners, when the server has LaTeX')
    expect(describeRule(parseRule('ai: the ai can really answer'), t)).toBe('when the ai can really answer')
  })

  it('has words for every condition of the three apps', () => {
    for (const rules of Object.values(RULES)) {
      for (const words of rules) for (const condition of parseRule(words)) expect(condition.plain(t), condition.words).not.toBe('')
    }
  })
})
