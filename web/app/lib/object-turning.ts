// Turning an object by hand, the same in every app (D1021, D1024, D1221): the turn handle's press and keys, the quarter
// turns of Format ▸ Rotate, the Rotate By… popover, and the line a screen reader is told afterwards. The pointer itself is
// `object-interaction.ts`'s; this composable is what each app used to write around it, once. The host says what differs:
// how an object is found and turned, and where its frame is on screen.
import { ref } from 'vue'
import { besideRect, type Point } from './geometry'
import type { Commit } from './object-gestures'
import type { ObjectInteraction } from './object-interaction'
import { degreesText, quarterTurn, SHIFT_STEP, stepTurn } from './turning'

type Translate = (msgid: string, vars?: Record<string, string | number>) => string

/** Where Rotate By… opens when its object is not on screen to stand beside. */
export const ROTATE_BY_FALLBACK: Point = { x: 120, y: 160 }
/** How wide the Rotate By… popover is, to place it beside the object (`RotatePopover.vue`). */
const ROTATE_BY_WIDTH = 264
/** The arrow keys on the turn handle: a degree each way (the handle is a slider for a screen reader). */
const KEY_STEPS: Record<string, number> = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }

/** What an app tells the turning about its objects. */
export interface TurningHost {
  t: Translate
  /** The angle object `id` has now, or `null` when it is gone. */
  angleOf(id: string): number | null
  /** Does object `id` turn at all (a chart does not)? The menu's quarter turns and Rotate By… ask this. */
  turns(id: string): boolean
  /** May the turn handle of object `id` be used now (it turns, it can be changed, it is not being written in)? */
  turnable(id: string): boolean
  /** A viewer may look but not change. */
  readonly readonly: boolean
  /** Tell a viewer that she can only look. */
  tellLookOnly(): void
  /** Send a turn of object `id` to `rotation` degrees; resolves truthy when it was taken. */
  turn(id: string, rotation: number): Promise<unknown>
  /** Select object `id` (Rotate By… is for the selected object). */
  select(id: string): void
  /** Where object `id` is drawn on screen, or `null` when it is not. */
  rectOf(id: string): DOMRect | null
  /** Give the focus back to the area, so that the keys reach it after the popover. */
  focus(): void
}

/** The Rotate By… popover that is open: its object and where it stands. */
export interface RotateByOpen extends Point {
  id: string
}

export function useObjectTurning(host: TurningHost, interaction: ObjectInteraction) {
  /** What a screen reader is told after a turn (a live region). */
  const said = ref('')
  const rotating = ref<RotateByOpen | null>(null)

  function say(rotation: number) {
    const { t } = host // called as `t(…)`, so that `scripts/extract_i18n.py` finds the words
    said.value = t('Turned to {degrees}', { degrees: degreesText(rotation) })
  }
  /** Turn `id` to `rotation` and, once it is taken, say the angle it has now. */
  async function turnAndSay(id: string, rotation: number) {
    if (await host.turn(id, rotation)) say(host.angleOf(id) ?? rotation)
  }

  /** A press on the turn handle: the turn follows the pointer, and the release sends it. */
  function handleDown(event: PointerEvent, id: string) {
    if (event.button !== 0 || !host.turnable(id)) return
    event.stopPropagation()
    event.preventDefault() // the handle takes no focus from the mouse: the area keeps it, so that Esc reaches it
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
    interaction.begin(id, 'turn', event)
  }

  /** The keys on the turn handle: an arrow turns a degree, with Shift 15° (the same keys turn it back), Home upright. */
  async function handleKey(event: KeyboardEvent, id: string) {
    const from = host.angleOf(id)
    if (from === null || !host.turnable(id)) return
    const step = KEY_STEPS[event.key]
    const to = step !== undefined ? stepTurn(from, step * (event.shiftKey ? SHIFT_STEP : 1)) : event.key === 'Home' ? 0 : null
    if (to === null) return
    event.preventDefault()
    event.stopPropagation()
    if (to !== from) await turnAndSay(id, to)
  }

  /** What `interaction.release()` sent: a turn is said, anything else is not. */
  function sayReleased(change: Commit | null) {
    if (change?.kind === 'rotate') say(change.rotation)
  }

  /** May the menu turn object `id`? A viewer is told that she can only look. */
  function menuMayTurn(id: string | null): id is string {
    if (id === null || host.angleOf(id) === null || !host.turns(id)) return false
    if (host.readonly) host.tellLookOnly()
    return !host.readonly
  }

  /** Format ▸ Rotate ▸ Rotate Right 90° / Rotate Left 90° (D1024, D1232): a quarter turn. */
  async function quarter(direction: 1 | -1, id: string | null) {
    if (!menuMayTurn(id)) return
    await turnAndSay(id, quarterTurn(host.angleOf(id)!, direction))
  }

  /** Format ▸ Rotate ▸ Rotate By…: the popover, beside the object unless a place is given. Its angles are previews on
   * the object until Done. */
  function openRotateBy(id: string | null, at?: Point) {
    if (!menuMayTurn(id)) return
    const rect = at ? null : host.rectOf(id)
    const where = at ?? (rect ? besideRect(rect, ROTATE_BY_WIDTH, window.innerWidth) : ROTATE_BY_FALLBACK)
    host.select(id)
    if (!interaction.startRotateBy(id)) return
    rotating.value = { id, x: where.x, y: where.y }
  }
  function previewRotateBy(angle: number) {
    if (rotating.value) interaction.previewRotateBy(angle)
  }
  async function doneRotateBy(angle: number) {
    rotating.value = null
    sayReleased(await interaction.finishRotateBy(angle))
    host.focus()
  }
  /** Esc: whatever turn or drag is being tried is dropped, and the object is as it was. True when there was one. */
  function cancel(): boolean {
    rotating.value = null
    return interaction.cancel()
  }
  function cancelRotateBy() {
    cancel()
    host.focus()
  }

  return { said, rotating, handleDown, handleKey, sayReleased, quarter, openRotateBy, previewRotateBy, doneRotateBy, cancel, cancelRotateBy }
}

export type ObjectTurning = ReturnType<typeof useObjectTurning>
