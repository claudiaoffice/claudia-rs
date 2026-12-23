<script setup lang="ts">
// The floating objects of a text, over their characters (D179, D560, E10.16): drawn here, in a layer of their own over
// the page, so that the editing of the words is not touched. An object hangs at the character it is anchored to, moved
// by the offset the model keeps (`floatBox`), which is where it is printed too. A container, a picture, a
// shape and a text box are all drawn (`lookOf`). A table is not drawn here: it is in the flow and `TableView.vue` is its
// only body (D1201). Click selects (and a click into the words lets go again, in `TextEditor.vue`); dragging moves the
// object, to where it is dropped (the paragraph nearest and the offset left over, D1023); the handles size it and the
// handle above turns it (`ObjectFrame.vue`, the same in all three apps, D1221); the right button selects it and opens its
// menu (D1225); double-click, Enter or F2 writes in a text box, a shape or a container (D1232); Delete removes an object; the arrow keys up and
// down hang it from the previous or next paragraph; Esc drops what is being tried.
//
// Two of these layers stand in a text (D1063): the one over the words, and one under them for the objects whose
// text wrap is "behind the text". The words are drawn above that one, so a press there goes to the words; while Ctrl
// is held, the layer comes up over the words and takes the press, and the pointer shows a hand (`grabbable`).
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { TEXT_LAYER, paintingOrder, pointer, type ParagraphAnchor } from '~/lib/objects'
import { descriptionOf } from '~/lib/text-container-names'
import { objectName, spoken } from '~/lib/descriptions'
import { imageDataUrl } from '~/lib/images'
import { containerView } from '~/lib/containers'
import { columnOf, floatBox, neighbour } from '~/lib/text-object-layer'
import type { Frame, Handle } from '~/lib/geometry'
import { CORNERS, HANDLES, NUDGE, NUDGE_FINE } from '~/lib/geometry'
import { useObjectInteraction } from '~/lib/object-interaction'
import { useObjectTurning } from '~/lib/object-turning'
import { canTurn } from '~/lib/turning'
import { stepsFor, type Place, type Spot } from '~/lib/text-object-host'
import { lookOf, type ObjectLook } from '~/lib/text-object-look'
import { useI18n } from '~/lib/i18n'
import { colorOf } from '~/lib/people'
import { anchorMark, wordAt } from '~/lib/anchor-mark'
import type { ComposesWindowSession } from '~/lib/window-session'
import { grabbable, wrapLabel, wrapOf } from '~/lib/wrap'

const props = defineProps<{
  session: ComposesWindowSession
  host: HTMLElement | null
  /** The layer under the words, for the objects that lie behind them; absent: the one over the words. */
  behind?: boolean
  tick: number
  /** Where, on the screen, the character at a place of the text is (`TextEditor.vue`'s `spotOf`); with `moved`, where
   * that object would hang from it, measured without its own room in the lines. */
  spotOf: (place: Place, moved?: string) => Spot | null
  /** The place of the text nearest a point of the screen (`TextEditor.vue`'s `placeAt`): where a dropped object hangs. */
  placeAt: (x: number, y: number) => Place | null
}>()
const emit = defineEmits<{ leave: []; menu: [at: { id: string; x: number; y: number }] }>()
const { t } = useI18n()
const session = props.session
const state = session.state

const layer = ref<HTMLElement | null>(null)
/** The container being written in: in the state, so that the object menu's Edit text can start it too. */
const editing = computed({
  get: () => state.editingObject,
  set: (id: string | null) => (state.editingObject = id),
})
const readonly = computed(() => state.me.role === 'viewer')

/** Is Ctrl held? Then an object behind the words can be taken hold of (D1063). */
const ctrl = ref(false)
const onModifier = (event: KeyboardEvent) => (ctrl.value = event.ctrlKey || event.metaKey)
const onBlur = () => (ctrl.value = false)
onMounted(() => {
  if (!props.behind) return
  window.addEventListener('keydown', onModifier)
  window.addEventListener('keyup', onModifier)
  window.addEventListener('blur', onBlur)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onModifier)
  window.removeEventListener('keyup', onModifier)
  window.removeEventListener('blur', onBlur)
})
/** The wrap an object says it has: only an object hung in the words has one; a slide's or a cell's is never behind. */
const wrapOfObject = (id: string) => {
  const a = state.objects[id]?.anchor as Partial<ParagraphAnchor> | undefined
  return a && 'holder' in a ? wrapOf(a).wrap : 'over'
}
const mine = (id: string) => (wrapOfObject(id) === 'behind') === !!props.behind

/** Where an object is, on the layer: its box (`floatBox`), the place it hangs from and that place's spot on the screen. */
interface Geometry {
  frame: Frame
  place: Place
  spot: Spot
  layer: DOMRect
}
function geometryOf(o: (typeof state.objects)[string]): Geometry | null {
  const layerBox = layer.value?.getBoundingClientRect()
  const host = props.host
  if (!layerBox || !host) return null
  const place = session.placeOf(o)
  const spot = place && props.spotOf(place)
  if (!place || !spot) return null
  const r = host.getBoundingClientRect()
  const css = getComputedStyle(host)
  const column = columnOf({ left: r.left, top: r.top, width: r.width, height: r.height }, parseFloat(css.paddingLeft) || 0, parseFloat(css.paddingRight) || 0)
  const f = floatBox(layerBox, spot, o.anchor, o.w, o.h, column, o.rotation)
  return { frame: { x: f.left, y: f.top, w: f.width, h: f.height }, place, spot, layer: layerBox }
}

/** The angle an object is drawn at: the turn being tried by the handle or by Rotate By…, else its own. */
function rotationOf(id: string): number {
  return interaction.rotationOf(id) ?? state.objects[id]?.rotation ?? 0
}
/** A picture and a shape with a fixed aspect keep their proportions when sized (the server refuses anything else, so
 * the screen must not offer it); a container and a text box are free. */
function aspectOf(id: string): number | null {
  const o = state.objects[id]
  if (!o) return null
  if (o.kind === 'image') {
    const asset = pointer(o, 'image') ? state.images[pointer(o, 'image')!] : null
    return asset ? asset.width / asset.height : null
  }
  const shape = pointer(o, 'shape')
  return (shape ? state.shapes[shape]?.aspect : null) ?? null
}

/** What the interaction needs of composes (`object-interaction.ts`): its area is the layer, in screen pixels, and an
 * object's frame is where `floatBox` puts it; a release becomes server steps (`text-object-host.ts`). */
const interaction = useObjectInteraction({
  get bounds() {
    const r = layer.value?.getBoundingClientRect()
    return { w: r?.width ?? 0, h: r?.height ?? 0 }
  },
  scale: 1,
  get readonly() {
    return readonly.value
  },
  tellLookOnly: () => session.tellLookOnly(), // a viewer's drag (UX-69)
  toUnits(event) {
    const r = layer.value!.getBoundingClientRect()
    return { x: event.clientX - r.left, y: event.clientY - r.top }
  },
  subject(id) {
    const o = state.objects[id]
    const g = o && geometryOf(o)
    return o && g ? { id, frame: g.frame, rotation: o.rotation, aspect: aspectOf(id), grid: null } : null
  },
  async commit(change) {
    const o = state.objects[change.id]
    const g = o && geometryOf(o)
    if (!o || !g) return false
    let dropped: { place: Place; spot: Spot } | null = null
    if (change.kind === 'move') {
      // the object hangs from the place nearest where its top left corner was dropped (a point inside it, not on its edge)
      // the place is the one the person sees under the corner; where it is, is read as the lines will be once the
      // object hangs there: without its own room (UX-128)
      const at = props.placeAt(g.layer.left + change.x + 1, g.layer.top + change.y + 1)
      const spot = at && (at.paragraph !== g.place.paragraph || at.offset !== g.place.offset) ? props.spotOf(at, o.id) : null
      if (at && spot) dropped = { place: at, spot }
    }
    for (const step of stepsFor(change, { layer: g.layer, start: g.frame, current: { place: g.place, spot: g.spot }, dropped })) {
      const ok =
        step.kind === 'move' ? await session.moveObject(o.id, step.place, step.away) : step.kind === 'resize' ? await session.resizeObject(o.id, step.w, step.h) : await session.rotateObject(o.id, step.rotation)
      if (!ok) return false
    }
    return true
  },
})

// ------------------------------------------------------------------------------ the anchor mark (D1352)
/** How high a line of the paragraph is, for the mark at a character of it. */
function lineHeightOf(paragraph: string): number {
  const el = props.host?.querySelector<HTMLElement>(`[data-paragraph="${CSS.escape(paragraph)}"]`)
  const css = el ? getComputedStyle(el) : null
  return (css && (parseFloat(css.lineHeight) || parseFloat(css.fontSize) * 1.4)) || 20
}
/** Where a place is, in words: "Paragraph 3 · after “allotment”". */
function whereLabel(at: Place): string {
  const index = state.paragraphs.findIndex((b) => b.id === at.paragraph)
  const paragraph = session.nameOf(at.paragraph) || t('Paragraph {n}', { n: index + 1 })
  const found = index >= 0 ? wordAt(state.paragraphs[index]!.text, at.offset) : null
  if (!found) return t('{paragraph} · at its start', { paragraph })
  return found.within ? t('{paragraph} · in “{word}”', { paragraph, word: found.word }) : t('{paragraph} · after “{word}”', { paragraph, word: found.word })
}
/** The mark of the selected object: where it hangs; while it is dragged, where it would hang and, faintly, where it
 *  hung (D1352). `null` when nothing in this layer is selected, or while it is written in. */
const mark = computed(() => {
  void props.tick
  const id = state.selectedObject
  if (!id || editing.value || !layer.value) return null
  const o = state.objects[id]
  if (!o || o.kind === 'table' || !mine(id)) return null
  const g = geometryOf(o)
  if (!g) return null
  const frame = interaction.frameOf(id) ?? g.frame
  const gesture = interaction.gesture.value
  const dragging = gesture?.subject.id === id && gesture.grab === 'move' && (frame.x !== g.frame.x || frame.y !== g.frame.y)
  // the place a drop would take: the character nearest the top left corner, as `commit` works it out (D1023)
  const at = dragging ? props.placeAt(g.layer.left + frame.x + 1, g.layer.top + frame.y + 1) : g.place
  const spot = at && (dragging ? props.spotOf(at, id) : g.spot)
  if (!at || !spot) return null
  const onLayer = (s: Spot) => ({ left: s.left - g.layer.left, top: s.top - g.layer.top })
  return {
    id,
    paragraph: at.paragraph,
    now: anchorMark(onLayer(spot), lineHeightOf(at.paragraph), frame),
    was: dragging ? anchorMark(onLayer(g.spot), lineHeightOf(g.place.paragraph), g.frame) : null,
    where: whereLabel(at),
    dragging,
  }
})

interface Placed {
  id: string
  style: Record<string, string>
  frame: Frame
}
const placed = computed<Placed[]>(() => {
  void props.tick
  if (!layer.value || !props.host) return []
  const out: Placed[] = []
  for (const o of paintingOrder(state.order[TEXT_LAYER], state.objects)) {
    // back to front, so that what lies in front is drawn on top (CODE-136, D1754)
    if (o.kind === 'table' || !mine(o.id)) continue // a table is in the flow: `TableView.vue` draws it
    const g = geometryOf(o)
    if (!g) continue
    const f = interaction.frameOf(o.id) ?? g.frame
    const turned = rotationOf(o.id)
    const turn: Record<string, string> = turned ? { transform: `rotate(${turned}deg)` } : {}
    out.push({ id: o.id, frame: f, style: { left: `${f.x}px`, top: `${f.y}px`, width: `${f.w}px`, height: `${f.h}px`, ...turn } })
  }
  return out
})

const placedById = computed(() => Object.fromEntries(placed.value.map((p) => [p.id, p])))
/** What colleagues have selected in this text (D1223). */
const others = computed(() => session.selectedByOthers())

const faceOf = (id: string) => {
  const o = state.objects[id]
  return o ? containerView(state, o, imageDataUrl) : null
}
const looks = computed<Record<string, ObjectLook>>(() => Object.fromEntries(Object.values(state.objects).filter((o) => o.kind !== 'table').map((o) => [o.id, lookOf(state, o)])))
/** What a screen reader reads the object by: its own name, its description as its description (UX-126); one with no
 * name yet says what it is and its description or words. How the words go round it follows (BITV 1.3.1). */
const read = (id: string) => {
  const o = state.objects[id]
  if (!o) return { name: '', description: '' }
  const name =
    o.kind === 'container'
      ? descriptionOf(o, faceOf(id)?.label ?? '', t)
      : objectName(o, { shape: pointer(o, 'shape') ? state.shapes[pointer(o, 'shape')!]?.name : undefined, words: o.paragraph?.text })
  const heard = spoken(o, session.nameOf(id) ?? o.name, name)
  // a named shape still says what it looks like after its name ("Shape 1, Triangle"), as its kind did before
  const look = o.kind === 'shape' && pointer(o, 'shape') ? state.shapes[pointer(o, 'shape')!]?.name : undefined
  const read = heard.name !== name && look ? { ...heard, name: `${heard.name}, ${look}` } : heard
  // how the words go round it follows its name, where it matters (BITV 1.3.1)
  const wrap = wrapOfObject(id)
  return wrap === 'over' ? read : { ...read, name: `${read.name}, ${wrapLabel(wrap)}` }
}
const label = (id: string) => read(id).name
const describedBy = (id: string) =>
  [read(id).description ? `described-${id}` : '', mark.value?.id === id ? `anchor-of-${id}` : ''].filter(Boolean).join(' ') || undefined

/** Give the keyboard to the object `id`, once it is drawn. */
function focusObject(id: string) {
  nextTick(() => (layer.value?.querySelector(`[data-object="${CSS.escape(id)}"]`) as HTMLElement | null)?.focus({ preventScroll: true }))
}

function select(id: string, event?: Event) {
  event?.stopPropagation()
  session.selectObject(id)
  focusObject(id)
}

// An object the session selects by itself (one just inserted from a menu) takes the keyboard from the words, or when
// nothing has it, so that its keys work at once: Esc lets go of it and goes back to the words (UX-104). A dialog, the
// chat or a field keeps the keyboard.
watch(
  () => [state.selectedObject, state.selectedObject ? !!placedById.value[state.selectedObject] : false] as const,
  ([id, shown]) => {
    if (!id || !shown || editing.value) return
    const active = document.activeElement
    if (active && active !== document.body && !active.matches('[data-testid=text]')) return
    focusObject(id)
  },
)

/** The words of a text box or a shape are written in an editor like the one on a slide (D1232); a container has
 * its own, for its definition. A picture, a chart and a table have no words (a table is written in its boxes). */
const WRITTEN_IN = ['container', 'text', 'shape']
async function beginEdit(id: string) {
  if (!WRITTEN_IN.includes(state.objects[id]?.kind ?? '')) return
  if (readonly.value) return session.tellLookOnly()
  if (state.selectedObject !== id) {
    // not selected yet (Tab, then Enter): its lock comes first, and with it the layer is drawn again; an editor opened
    // before that lost the keyboard and closed on the same key (UX-127)
    const selecting = session.selectObject(id)
    focusObject(id)
    await selecting
    if (state.selectedObject !== id) return // a colleague has it
    await nextTick()
  } else select(id)
  editing.value = id
}
const wordsEditor = ref<{ focus(): void } | null>(null)
const setWordsEditor = (el: unknown) => {
  wordsEditor.value = (el as { focus(): void } | null) ?? null
}
// the editor of words takes the keyboard whether it was asked for here or by the object's menu (Edit text)
watch(editing, async (id) => {
  if (!id || state.objects[id]?.kind === 'container') return
  await nextTick()
  wordsEditor.value?.focus()
})
/** Take the words of the editor as typing: only what differs from the box's words is written (step G). */
async function commitWords(id: string, text: string) {
  const current = state.objects[id]
  done()
  if (current?.paragraph && text !== current.paragraph.text) await session.writeWords(id, text)
}
function done() {
  editing.value = null
  focusObject(state.selectedObject ?? '')
}
async function commit(id: string, text: string) {
  const object = state.objects[id]
  const definition = object ? pointer(object, 'container') : null
  done()
  if (definition) await session.setContainerSource(definition, text)
}

async function onKey(event: KeyboardEvent, id: string) {
  if (editing.value) return
  const o = state.objects[id]
  if (!o) return
  if (event.key === 'Enter' || event.key === 'F2') {
    event.preventDefault()
    return beginEdit(id)
  }
  if (event.key === 'Escape') {
    event.preventDefault()
    if (interaction.cancel()) return // what was being tried is dropped, the object is as it was
    session.selectObject(null)
    return emit('leave')
  }
  if (readonly.value) {
    // a viewer's Delete or arrow: nothing changes, and she is told why (UX-69)
    if (['Delete', 'Backspace', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(event.key)) {
      event.preventDefault()
      session.tellLookOnly()
    }
    return
  }
  if (event.key === 'Delete' || event.key === 'Backspace') {
    event.preventDefault()
    return void session.removeObject(id)
  }
  if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
    event.preventDefault()
    const to = neighbour(state.paragraphs.map((b) => b.id), o.anchor.holder, event.key === 'ArrowDown' ? 1 : -1)
    if (to !== o.anchor.holder) await session.moveObject(id, { paragraph: to, offset: 0 })
  }
  if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
    // sideways it stays at its character and moves off it, a step as in creates (the contract's "arrows nudge")
    event.preventDefault()
    const place = session.placeOf(o)
    const by = (event.shiftKey ? NUDGE_FINE : NUDGE) * (event.key === 'ArrowRight' ? 1 : -1)
    if (place) await session.moveObject(id, place, { dx: (o.anchor.dx ?? 0) + by, dy: o.anchor.dy ?? 0 })
  }
}

// ------------------------------------------------------------------------------ the pointer: drag, size, turn (D1221)
/** A press on the object: it is selected, and dragging moves it. Another button only selects (the menu is its own). */
function onDown(event: PointerEvent, id: string) {
  select(id, event)
  if (editing.value !== id) event.preventDefault() // a press is the object's: the browser puts no caret into it, and the text's caret stays
  if (event.button !== 0 || editing.value === id) return // (a viewer's drag goes on: it is told, and changes nothing)
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(id, 'move', event)
}
function onHandle(event: PointerEvent, id: string, handle: Handle) {
  if (event.button !== 0 || readonly.value) return
  event.stopPropagation()
  ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  interaction.begin(id, handle, event)
}
/** Turning an object of this layer: the turn handle's press and keys, and Rotate By…, which the menus open through
 * `TextEditor.vue` (`lib/object-turning.ts`, the same in all three apps). */
const turnHandle = useObjectTurning(
  {
    t,
    angleOf: (id) => state.objects[id]?.rotation ?? null,
    turns: (id) => turnable(id),
    turnable: (id) => turnable(id) && !readonly.value,
    get readonly() {
      return readonly.value
    },
    tellLookOnly: () => session.tellLookOnly(),
    turn: (id, rotation) => session.rotateObject(id, rotation),
    select: (id) => select(id),
    rectOf: (id) => layer.value?.querySelector(`[data-object="${CSS.escape(id)}"]`)?.getBoundingClientRect() ?? null,
    focus: () => state.selectedObject && focusObject(state.selectedObject),
  },
  interaction,
)
/** What a screen reader is told after a turn. */
const turnSaid = turnHandle.said
const { rotating } = turnHandle
const { rotatePreview } = interaction
defineExpose({
  /** Is object `id` drawn in this layer (behind the words, or over them)? */
  holds: mine,
  /** Format ▸ Rotate By…: the popover for object `id`, beside it unless a place is given. */
  openRotateBy: turnHandle.openRotateBy,
})
async function onUp() {
  turnHandle.sayReleased(await interaction.release())
}

/** The right button: the object is selected and its menu opens where it was pressed, and nothing below it (the words,
 * the paragraph menu) is reached (D1225). Shift + right button is still the browser's own menu. */
function onContext(event: MouseEvent, id: string) {
  if (event.shiftKey && event.clientX !== 0) return
  event.preventDefault()
  event.stopPropagation()
  select(id)
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const keyboard = event.clientX === 0 && event.clientY === 0
  emit('menu', { id, x: keyboard ? rect.left + rect.width / 2 : event.clientX, y: keyboard ? rect.top + rect.height / 2 : event.clientY })
}

const handlesOf = (id: string): Handle[] => (aspectOf(id) !== null ? CORNERS : HANDLES)
/** The turn handle would be above the top of the page: it goes below the object. */
const handleBelow = (p: Placed) => p.frame.y < 60
const turnable = (id: string) => !!state.objects[id] && canTurn(state.objects[id]!.kind)
</script>

<template>
  <div
    ref="layer"
    class="layer"
    :class="{ behind, grab: behind && grabbable('behind', ctrl) }"
    :data-testid="behind ? 'object-layer-behind' : 'object-layer'"
  >
    <p class="sr" role="status" aria-live="polite">{{ turnSaid }}</p>
    <Teleport to="body">
      <RotatePopover v-if="rotating && rotatePreview" :x="rotating.x" :y="rotating.y" :rotation="rotatePreview.from" @preview="turnHandle.previewRotateBy" @done="turnHandle.doneRotateBy" @cancel="turnHandle.cancelRotateBy" />
    </Teleport>
    <div
      v-for="p in placed"
      :key="p.id"
      class="object"
      :class="[{ selected: p.id === state.selectedObject }, `kind-${state.objects[p.id]?.kind}`]"
      :style="p.style"
      :data-object="p.id"
      role="button"
      tabindex="0"
      :aria-label="label(p.id)"
      :aria-describedby="describedBy(p.id)"
      @pointerdown="onDown($event, p.id)"
      @pointermove="interaction.move($event)"
      @pointerup="onUp"
      @pointercancel="onUp"
      @contextmenu="onContext($event, p.id)"
      @dblclick.stop="beginEdit(p.id)"
      @keydown="onKey($event, p.id)"
    >
      <span v-if="read(p.id).description" :id="`described-${p.id}`" class="sr-only">{{ read(p.id).description }}</span>
      <template v-if="looks[p.id]?.container">
        <template v-if="faceOf(p.id)">
          <ContainerEditor
            v-if="editing === p.id"
            :text="faceOf(p.id)!.definition.source"
            :label="faceOf(p.id)!.label"
            :turn="rotationOf(p.id)"
            @commit="commit(p.id, $event)"
            @cancel="done"
          />
          <ContainerFace v-else :src="faceOf(p.id)!.src" :status="faceOf(p.id)!.status" :label="faceOf(p.id)!.label" />
        </template>
      </template>
      <img v-else-if="looks[p.id]?.picture" class="picture" :src="looks[p.id]!.picture" alt="" draggable="false" >
      <p v-else-if="looks[p.id]?.unsupported" class="unsupported">{{ t('A chart is not shown in a text yet.') }}</p>
      <template v-else-if="looks[p.id]">
        <svg v-if="looks[p.id]!.outline" class="shape" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
          <path :d="looks[p.id]!.outline!.path" vector-effect="non-scaling-stroke" :style="looks[p.id]!.outline!.paint" />
        </svg>
        <div v-if="looks[p.id]!.words" class="words" :class="{ writing: editing === p.id }" :style="{ ...looks[p.id]!.words!.css, ...looks[p.id]!.words!.area }">
          <ParagraphEditor
            v-if="editing === p.id"
            :ref="setWordsEditor"
            :text="looks[p.id]!.words!.text"
            :label="t('text of the object')"
            @commit="commitWords(p.id, $event)"
            @cancel="done"
          />
          <ParagraphWords v-else :text="looks[p.id]!.words!.text" />
        </div>
      </template>
      <ObjectFrame
        v-if="p.id === state.selectedObject && !readonly && !editing"
        :handles="handlesOf(p.id)"
        :turnable="turnable(p.id)"
        :turn="rotationOf(p.id)"
        :turning="interaction.turningNow(p.id)"
        :below="handleBelow(p)"
        @handle="(e, h) => onHandle(e, p.id, h)"
        @turn-down="(e) => turnHandle.handleDown(e, p.id)"
        @turn-key="(e) => turnHandle.handleKey(e, p.id)"
      />
    </div>
    <!-- what colleagues have selected: their colour and name (D1223) -->
    <template v-for="o in others" :key="`${o.user}:${o.id}`">
      <OtherOnObject v-if="placedById[o.id]" :other="o" :color="colorOf(state, o.user)" :style="placedById[o.id]!.style" />
    </template>
    <!-- where the selected object hangs (D1352): never printed, not read out (its description says it in words) -->
    <template v-if="mark">
      <svg class="anchor-line" aria-hidden="true">
        <polyline v-if="mark.was" class="was" :points="mark.was.line" />
        <polyline :points="mark.now.line" />
      </svg>
      <span v-if="mark.was" class="anchor-mark was" aria-hidden="true" :style="{ left: `${mark.was.left}px`, top: `${mark.was.top}px`, height: `${mark.was.height}px` }" />
      <span class="anchor-mark" data-testid="anchor-mark" :data-paragraph="mark.paragraph" aria-hidden="true" :style="{ left: `${mark.now.left}px`, top: `${mark.now.top}px`, height: `${mark.now.height}px` }" />
      <span v-if="mark.dragging" class="anchor-label" data-testid="anchor-label" aria-hidden="true" :style="{ left: `${mark.now.left}px`, top: `${mark.now.top}px` }">{{ mark.where }}</span>
      <span :id="`anchor-of-${mark.id}`" class="sr">{{ t('Hangs from {where}', { where: mark.where }) }}</span>
    </template>
  </div>
</template>

<style scoped>
.anchor-line {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
  pointer-events: none;
}
.anchor-line polyline {
  fill: none;
  stroke: var(--iris, #5b4bc4);
  stroke-width: 1.5;
  stroke-dasharray: 3 3;
}
.anchor-line polyline.was {
  opacity: 0.3;
}
.anchor-mark {
  position: absolute;
  width: 2.5px;
  margin-left: -1.25px;
  background: var(--iris, #5b4bc4);
  border-radius: 1px;
  pointer-events: none;
}
.anchor-mark::before {
  content: '';
  position: absolute;
  left: -3.5px;
  top: -9px;
  width: 5px;
  height: 5px;
  border: 2px solid var(--iris, #5b4bc4);
  border-radius: 50%;
  background: var(--paper, #f7f3ec);
}
.anchor-mark.was {
  opacity: 0.3;
}
.anchor-label {
  position: absolute;
  transform: translate(-50%, calc(-100% - 14px));
  padding: 3px 10px;
  border-radius: 13px;
  background: var(--ink, #1f1a33);
  color: var(--paper, #f7f3ec);
  font-size: 11.5px;
  white-space: nowrap;
  pointer-events: none;
}
.layer {
  position: absolute;
  inset: 0;
  z-index: 2; /* over the words (`.doc` is 1); the layer under them is 0 */
  pointer-events: none;
}
.object {
  position: absolute;
  pointer-events: auto;
  cursor: default;
}
/* the layer under the words: the words are above it, so it takes no press, until Ctrl is held; then it comes up over
   the words, the object shows a hand, and the rest of the page still answers to the words (D1063) */
.layer.behind {
  z-index: 0;
}
.layer.behind .object {
  pointer-events: none;
}
.layer.behind.grab {
  z-index: 3;
}
.layer.behind.grab .object {
  pointer-events: auto;
  cursor: grab;
}
.layer.behind.grab .object:active {
  cursor: grabbing;
}

/* only a container is a framed card; a picture, a shape and a text box bring their own look */
.object.kind-container {
  background: var(--paper);
  border: 1px solid var(--line);
  box-shadow: var(--shadow);
}
.object.selected {
  outline: 2px solid var(--iris);
}
.object:focus-visible {
  outline: 3px solid var(--iris);
  outline-offset: 2px;
}
.picture {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: contain;
  pointer-events: none;
  user-select: none;
}
.shape {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  overflow: visible;
}
.words {
  position: absolute;
  overflow: hidden;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  pointer-events: none;
}
.words.writing {
  pointer-events: auto;
}
.unsupported {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  padding: 8px;
  text-align: center;
  font-size: 0.85em;
  color: var(--muted);
  background: var(--paper);
  border: 1px dashed var(--line);
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  margin: -1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}
</style>
