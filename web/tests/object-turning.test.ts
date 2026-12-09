import { describe, expect, it, vi } from 'vitest'
import { useObjectInteraction } from '~/lib/object-interaction'
import { ROTATE_BY_FALLBACK, useObjectTurning, type TurningHost } from '~/lib/object-turning'
import { turnCss } from '~/lib/geometry'

/** One object `o1`, turned `rotation` degrees; a host that remembers what it was asked. */
function setup(options: { rotation?: number; readonly?: boolean; turns?: boolean; accept?: boolean; rect?: DOMRect | null } = {}) {
  const object = { rotation: options.rotation ?? 0 }
  const turned: Array<[string, number]> = []
  const told = vi.fn()
  const focus = vi.fn()
  const select = vi.fn()
  const interaction = useObjectInteraction({
    bounds: { w: 1600, h: 900 },
    scale: 1,
    get readonly() {
      return !!options.readonly
    },
    toUnits: (e) => ({ x: e.clientX, y: e.clientY }),
    subject: (id) => (id === 'o1' ? { id, frame: { x: 100, y: 100, w: 200, h: 100 }, rotation: object.rotation, aspect: null, grid: null } : null),
    async commit(change) {
      if (change.kind === 'rotate') {
        turned.push([change.id, change.rotation])
        object.rotation = change.rotation
      }
    },
  })
  const host: TurningHost = {
    t: (msgid, vars) => msgid.replace('{degrees}', String(vars?.degrees)),
    angleOf: (id) => (id === 'o1' ? object.rotation : null),
    turns: () => options.turns ?? true,
    turnable: () => !options.readonly && (options.turns ?? true),
    get readonly() {
      return !!options.readonly
    },
    tellLookOnly: told,
    async turn(id, rotation) {
      if (options.accept === false) return false
      turned.push([id, rotation])
      object.rotation = rotation
      return true
    },
    select,
    rectOf: () => (options.rect === undefined ? null : options.rect),
    focus,
  }
  const turning = useObjectTurning(host, interaction)
  return { turning, interaction, object, turned, told, focus, select }
}

const key = (k: string, shiftKey = false) => ({ key: k, shiftKey, preventDefault: vi.fn(), stopPropagation: vi.fn() }) as unknown as KeyboardEvent
const press = (button = 0) =>
  ({ button, clientX: 200, clientY: 50, pointerId: 1, currentTarget: { setPointerCapture: vi.fn() }, stopPropagation: vi.fn(), preventDefault: vi.fn() }) as unknown as PointerEvent

describe('turning an object by hand, the same in every app', () => {
  it('[must not break: E11.9] turns by a degree with an arrow key, by 15° with Shift, upright with Home, and says the angle', async () => {
    // The key risk of moving the turning code out of three components: the keys on the turn handle stop turning,
    // or turn one app's objects differently from another's.
    const { turning, turned } = setup({ rotation: 10 })
    await turning.handleKey(key('ArrowRight'), 'o1')
    await turning.handleKey(key('ArrowLeft', true), 'o1')
    await turning.handleKey(key('Home'), 'o1')
    expect(turned).toEqual([['o1', 11], ['o1', 356], ['o1', 0]])
    expect(turning.said.value).toBe('Turned to 0°')
  })

  it('leaves other keys alone, and sends nothing when the angle would not change', async () => {
    const { turning, turned } = setup({ rotation: 0 })
    const other = key('a')
    await turning.handleKey(other, 'o1')
    await turning.handleKey(key('Home'), 'o1')
    expect(turned).toEqual([])
    expect(other.preventDefault).not.toHaveBeenCalled()
  })

  it('does nothing with the keys or a press when the handle cannot be used', async () => {
    const { turning, turned, interaction } = setup({ readonly: true })
    await turning.handleKey(key('ArrowRight'), 'o1')
    turning.handleDown(press(), 'o1')
    expect(turned).toEqual([])
    expect(interaction.gesture.value).toBeNull()
  })

  it('a press on the handle with the main button begins a turn; another button does not', () => {
    const { turning, interaction } = setup()
    turning.handleDown(press(2), 'o1')
    expect(interaction.gesture.value).toBeNull()
    turning.handleDown(press(), 'o1')
    expect(interaction.turningNow('o1')).toBe(true)
  })

  it('says the angle a released turn was sent at, and nothing for a move', () => {
    const { turning } = setup()
    turning.sayReleased({ kind: 'move', id: 'o1', x: 1, y: 2 })
    expect(turning.said.value).toBe('')
    turning.sayReleased({ kind: 'rotate', id: 'o1', rotation: 45 })
    expect(turning.said.value).toBe('Turned to 45°')
  })
})

describe('a quarter turn (Format ▸ Rotate)', () => {
  it('turns a quarter right or left and says the angle the object has now', async () => {
    const { turning, turned } = setup({ rotation: 30 })
    await turning.quarter(1, 'o1')
    await turning.quarter(-1, 'o1')
    expect(turned).toEqual([['o1', 120], ['o1', 30]])
    expect(turning.said.value).toBe('Turned to 30°')
  })

  it('tells a viewer that she can only look, and turns nothing', async () => {
    const { turning, turned, told } = setup({ readonly: true })
    await turning.quarter(1, 'o1')
    expect(told).toHaveBeenCalledOnce()
    expect(turned).toEqual([])
  })

  it('does nothing for an object that does not turn, or one that is gone', async () => {
    const { turning, turned, told } = setup({ turns: false })
    await turning.quarter(1, 'o1')
    await turning.quarter(1, 'gone')
    await turning.quarter(1, null)
    expect(turned).toEqual([])
    expect(told).not.toHaveBeenCalled()
  })

  it('says nothing when the server refuses the turn', async () => {
    const { turning } = setup({ accept: false })
    await turning.quarter(1, 'o1')
    expect(turning.said.value).toBe('')
  })
})

describe('Rotate By… (D1024)', () => {
  it('opens beside the object, selects it, and previews each angle on the object until Done sends one turn', async () => {
    vi.stubGlobal('window', { innerWidth: 1000 })
    const rect = { left: 100, top: 40, right: 300 } as DOMRect
    const { turning, interaction, turned, select, focus } = setup({ rect })
    turning.openRotateBy('o1')
    expect(select).toHaveBeenCalledWith('o1')
    expect(turning.rotating.value).toEqual({ id: 'o1', x: 312, y: 40 })
    turning.previewRotateBy(20)
    expect(interaction.rotationOf('o1')).toBe(20)
    expect(turned).toEqual([])
    await turning.doneRotateBy(25)
    expect(turned).toEqual([['o1', 25]])
    expect(turning.rotating.value).toBeNull()
    expect(turning.said.value).toBe('Turned to 25°')
    expect(focus).toHaveBeenCalled()
    vi.unstubAllGlobals()
  })

  it('opens where it is asked to, or at one fallback place when the object is not on screen', () => {
    const asked = setup()
    asked.turning.openRotateBy('o1', { x: 5, y: 6 })
    expect(asked.turning.rotating.value).toEqual({ id: 'o1', x: 5, y: 6 })
    const unseen = setup({ rect: null })
    unseen.turning.openRotateBy('o1')
    expect(unseen.turning.rotating.value).toEqual({ id: 'o1', ...ROTATE_BY_FALLBACK })
  })

  it('Cancel drops the preview: the object is as it was and nothing is sent', () => {
    const { turning, interaction, turned, focus } = setup({ rotation: 10 })
    turning.openRotateBy('o1', { x: 0, y: 0 })
    turning.previewRotateBy(90)
    turning.cancelRotateBy()
    expect(turning.rotating.value).toBeNull()
    expect(interaction.rotationOf('o1')).toBeNull()
    expect(turned).toEqual([])
    expect(focus).toHaveBeenCalled()
  })

  it('a preview after the popover has closed changes nothing', () => {
    const { turning, interaction } = setup()
    turning.previewRotateBy(90)
    expect(interaction.rotationOf('o1')).toBeNull()
  })

  it('tells a viewer that she can only look, and does not open', () => {
    const { turning, told } = setup({ readonly: true })
    turning.openRotateBy('o1')
    expect(told).toHaveBeenCalledOnce()
    expect(turning.rotating.value).toBeNull()
  })

  it('does not open for an object that does not turn', () => {
    const { turning } = setup({ turns: false })
    turning.openRotateBy('o1')
    expect(turning.rotating.value).toBeNull()
  })

  it('Esc drops whatever turn is being tried, and says whether there was one', () => {
    const { turning } = setup()
    expect(turning.cancel()).toBe(false)
    turning.openRotateBy('o1', { x: 0, y: 0 })
    expect(turning.cancel()).toBe(true)
    expect(turning.rotating.value).toBeNull()
  })
})

describe('turnCss', () => {
  it('turns a drawn frame, and leaves an upright one without a transform', () => {
    expect(turnCss(0)).toEqual({})
    expect(turnCss(30)).toEqual({ transform: 'rotate(30deg)' })
  })
})
