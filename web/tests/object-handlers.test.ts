// What the object entries do (AR-20): the same entries in the three workspaces' menus and in an object's own menu,
// each bound to what the workspace or the object under the pointer can do. Where they stand and when they fit is the
// definition's; this is what they do.
import { describe, expect, it, vi } from 'vitest'
import { DEFINITIONS } from '~/lib/menus.generated'
import { handlerGaps } from '~/lib/menus/assemble'
import { CONTAINER_KINDS, objectHandlers, SHAPE_KINDS, workspaceObjectHandlers, type ObjectTarget, type ObjectWorkspace } from '~/lib/menus/object-handlers'

const t = (msgid: string) => msgid

function target(over: Partial<ObjectTarget> = {}): ObjectTarget {
  return { describe: vi.fn(), editText: vi.fn(), styleMenu: vi.fn(), rotateBy: vi.fn(), remove: vi.fn(), ...over }
}

function workspace(over: Partial<ObjectWorkspace> = {}): ObjectWorkspace {
  return {
    reference: vi.fn(),
    goToTarget: { run: vi.fn(), here: () => true },
    step: vi.fn(),
    insertImage: vi.fn(),
    insertTextBox: vi.fn(),
    insertContainer: vi.fn(),
    shapes: { insert: vi.fn(), library: () => SHAPE_KINDS.map((id) => ({ id })) },
    dialog: vi.fn(),
    ...over,
  }
}

describe("an object's entries", () => {
  it('describe, edit, style, turn and delete the object they are given', () => {
    const o = target()
    const handlers = objectHandlers(t, o)
    for (const id of ['format.describe', 'edit.edit-text', 'format.apply-style', 'format.look', 'format.rotate-by', 'edit.delete']) handlers[id]!.run()
    expect(o.describe).toHaveBeenCalledOnce()
    expect(o.editText).toHaveBeenCalledOnce()
    expect(o.styleMenu).toHaveBeenNthCalledWith(1, 'apply')
    expect(o.styleMenu).toHaveBeenNthCalledWith(2)
    expect(o.rotateBy).toHaveBeenCalledOnce()
    expect(o.remove).toHaveBeenCalledOnce()
  })

  it("says the workspace's own reason why an entry cannot run now", () => {
    const handlers = objectHandlers(t, target({ describe: { run: vi.fn(), notNow: () => 'Select one object for this.' }, styleNotNow: () => 'No style here.' }))
    expect(handlers['format.describe']!.notNow?.()).toBe('Select one object for this.')
    expect(handlers['format.apply-style']!.notNow?.()).toBe('No style here.')
    expect(handlers['format.look']!.notNow?.()).toBe('No style here.')
    expect(handlers['edit.edit-text']!.notNow).toBeUndefined()
  })

  it('leaves Cut and Copy to the window unless the object brings its clipboard', () => {
    expect(objectHandlers(t, target())['edit.cut']).toBeUndefined()
    const clip = { cut: vi.fn(), copy: vi.fn() }
    const handlers = objectHandlers(t, target({ clip }))
    handlers['edit.cut']!.run()
    handlers['edit.copy']!.run()
    expect(clip.cut).toHaveBeenCalledOnce()
    expect(clip.copy).toHaveBeenCalledOnce()
    expect(handlers['edit.cut']!.notNow?.()).toBeNull()
  })

  it('clips only a picture where only pictures go onto the clipboard (D1229)', () => {
    const clip = (kind: string) => objectHandlers(t, target({ clip: { cut: vi.fn(), copy: vi.fn(), picturesOnly: () => kind } }))
    expect(clip('image')['edit.copy']!.notNow?.()).toBeNull()
    expect(clip('shape')['edit.cut']!.notNow?.()).toBe('Only a picture can be cut or copied.')
    expect(clip('shape')['edit.copy']!.notNow?.()).toBe('Only a picture can be cut or copied.')
  })
})

describe("the object entries of a workspace's menus", () => {
  it('[must not break: E11.10] gives every app the same object entries, each one its menus have', () => {
    const handlers = workspaceObjectHandlers(t, target(), workspace())
    for (const app of ['composes', 'computes', 'creates'] as const) expect(handlerGaps(DEFINITIONS[app], handlers).unknown).toEqual([])
    expect(Object.keys(handlers).sort()).toEqual(
      [
        'edit.delete',
        'edit.edit-text',
        'edit.go-to-target',
        'edit.image',
        'edit.reference',
        'edit.select-next-object',
        'edit.select-previous-object',
        'edit.text-box',
        'format.all-styles',
        'format.apply-style',
        'format.colours',
        'format.describe',
        'format.look',
        'format.rotate-by',
        'view.authors',
        ...CONTAINER_KINDS.map((kind) => `insert.container.${kind}`),
        ...SHAPE_KINDS.map((kind) => `insert.shape.${kind}`),
      ].sort(),
    )
  })

  it('inserts what the person asked for, a container of each kind', () => {
    const w = workspace()
    const handlers = workspaceObjectHandlers(t, target(), w)
    handlers['edit.image']!.run()
    handlers['edit.text-box']!.run()
    for (const kind of CONTAINER_KINDS) handlers[`insert.container.${kind}`]!.run()
    expect(w.insertImage).toHaveBeenCalledOnce()
    expect(w.insertTextBox).toHaveBeenCalledOnce()
    expect(vi.mocked(w.insertContainer).mock.calls.map(([kind]) => kind)).toEqual([...CONTAINER_KINDS])
  })

  it('inserts each shape that the library has, and says why where it cannot', () => {
    const insert = vi.fn()
    const shapesOf = (shapes: Partial<ObjectWorkspace['shapes']>) =>
      workspaceObjectHandlers(t, target(), workspace({ shapes: { insert, library: () => [{ id: 'circle' }], ...shapes } }))
    const handlers = shapesOf({})
    for (const kind of SHAPE_KINDS) handlers[`insert.shape.${kind}`]!.run()
    expect(insert.mock.calls).toEqual([['circle'], ['rectangle'], ['triangle']])
    expect(handlers['insert.shape.circle']!.notNow?.()).toBeNull()
    expect(handlers['insert.shape.triangle']!.notNow?.()).toBe('This server offers no such shape.')
    const elsewhere = shapesOf({ notNow: () => 'Show a slide first.' })
    expect(elsewhere['insert.shape.circle']!.notNow?.()).toBe('Show a slide first.')
    expect(elsewhere['insert.shape.triangle']!.notNow?.()).toBe('Show a slide first.')
    expect(shapesOf({ notNow: () => null })['insert.shape.triangle']!.notNow?.()).toBe('This server offers no such shape.')
  })

  it('steps through the objects, opens the styles and colours, and makes a reference', () => {
    const w = workspace()
    const handlers = workspaceObjectHandlers(t, target(), w)
    handlers['edit.select-next-object']!.run()
    handlers['edit.select-previous-object']!.run()
    handlers['format.all-styles']!.run()
    handlers['format.colours']!.run()
    handlers['edit.reference']!.run()
    expect(vi.mocked(w.step).mock.calls).toEqual([[1], [-1]])
    expect(vi.mocked(w.dialog).mock.calls).toEqual([['styles'], ['colours']])
    expect(w.reference).toHaveBeenCalledOnce()
  })

  it('goes to the target of a reference, and says when there is none here', () => {
    const go = vi.fn()
    let here = true
    const handlers = workspaceObjectHandlers(t, target(), workspace({ goToTarget: { run: go, here: () => here } }))
    expect(handlers['edit.go-to-target']!.notNow?.()).toBeNull()
    handlers['edit.go-to-target']!.run()
    expect(go).toHaveBeenCalledOnce()
    here = false
    expect(handlers['edit.go-to-target']!.notNow?.()).toBe('There is no reference here.')
  })

  it("shows the authors where the app tracks them, and says it is not here yet where it does not", () => {
    let on = false
    const authors = { on: () => on, toggle: vi.fn(() => (on = !on)) }
    const tracked = workspaceObjectHandlers(t, target(), workspace({ authors }))['view.authors']!
    tracked.run()
    expect(authors.toggle).toHaveBeenCalledOnce()
    expect(tracked.checked?.()).toBe(true)
    const untracked = workspaceObjectHandlers(t, target(), workspace())['view.authors']!
    expect(untracked.notNow?.()).toBe('This is not here yet.')
    expect(untracked.checked?.()).toBe(false)
  })
})
