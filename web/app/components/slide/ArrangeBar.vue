<script setup lang="ts">
// The arrange bar (E10.37): it floats above the objects selected on a slide and lines them up with the anchor, the
// selection or the slide, makes them the same width, height or size (D2504), stacks, docks, fills or stretches them
// (D2505–D2507), swaps two (D2508), or spaces them out (D2503). A toolbar: Tab reaches it once, the arrow keys move
// between its controls (BITV). Pointing at a button or focusing it asks for a preview of what it does; nothing moves until a click
// or Enter.
import { ref, watch } from 'vue'
import { ALIGN_TO, AXES, EDGES, MEASURES, STEPS, type AlignTo, type Arrangement, type Axis, type Edge, type Measure, type Step } from '~/lib/arrange'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{
  /** What the objects line up with. */
  to: AlignTo
  /** Whether distributing keeps a fixed gap, and the gap in slide units; else it spaces evenly. */
  fixed: boolean
  gap: number
  /** What the last arrangement came to, for a screen reader (the bar's live region). */
  said: string
  /** How many objects are selected: *Swap* takes exactly two. */
  count: number
}>()
const emit = defineEmits<{
  align: [edge: Edge]
  distribute: [axis: Axis]
  size: [measure: Measure]
  step: [step: Step, axis: Axis]
  swap: []
  to: [to: AlignTo]
  fixed: [fixed: boolean]
  gap: [gap: number]
  preview: [arrangement: Arrangement | null]
}>()

const NAMES: Record<Edge, () => string> = {
  left: () => t('Align left edges'),
  centre: () => t('Align centres'),
  right: () => t('Align right edges'),
  top: () => t('Align tops'),
  middle: () => t('Align middles'),
  bottom: () => t('Align bottoms'),
}
const AXIS_NAMES: Record<Axis, () => string> = {
  across: () => t('Distribute horizontally'),
  down: () => t('Distribute vertically'),
}
const MEASURE_NAMES: Record<Measure, () => string> = {
  width: () => t('Same width'),
  height: () => t('Same height'),
  size: () => t('Same size'),
}
const STEP_NAMES: Record<Step, Record<Axis, () => string>> = {
  stack: { across: () => t('Stack across, in the order picked'), down: () => t('Stack down, in the order picked') },
  dock: { across: () => t('Dock across to the anchor'), down: () => t('Dock down to the anchor') },
  fill: { across: () => t('Fill across up to the anchor'), down: () => t('Fill down up to the anchor') },
  stretch: { across: () => t('Stretch across to the anchor\'s far edge'), down: () => t('Stretch down to the anchor\'s far edge') },
}
const TARGETS: Record<AlignTo, () => string> = {
  anchor: () => t('to the anchor'),
  selection: () => t('to the selection'),
  slide: () => t('to the slide'),
  content: () => t('to the content area'),
  grid: () => t('to the grid'),
}
/** The icon of each edge: the line it aligns at, and two boxes against it. */
const ICONS: Record<Edge, string> = {
  left: 'M3 2v16M5 5h9v3H5zM5 12h6v3H5z',
  centre: 'M10 2v16M4 5h12v3H4zM6.5 12h7v3h-7z',
  right: 'M17 2v16M6 5h9v3H6zM9 12h6v3H9z',
  top: 'M2 3h16M5 5h3v9H5zM12 5h3v6h-3z',
  middle: 'M2 10h16M5 4h3v12H5zM12 6.5h3v7h-3z',
  bottom: 'M2 17h16M5 6h3v9H5zM12 9h3v6h-3z',
}
/** The icon of each measure: the boxes alike in it, and the line that measures it. */
const MEASURE_ICONS: Record<Measure, string> = {
  width: 'M2 3v4M18 3v4M2 5h16M4 10h12v3H4zM4 15h12v3H4z',
  height: 'M3 2h4M3 18h4M5 2v16M9 4h3v12H9zM15 4h3v12h-3z',
  size: 'M3 3h6v6H3zM11 3h6v6h-6zM3 11h6v6H3zM11 11h6v6h-6z',
}
/** The icon of each direction: the outer lines that stay, and a box spaced between them. */
const AXIS_ICONS: Record<Axis, string> = {
  across: 'M3 3v14M17 3v14M8.5 6h3v8h-3z',
  down: 'M3 3h14M3 17h14M6 8.5h8v3H6z',
}
/** The icon of each step: the anchor as a double line or a box, and the objects as they end up against it. */
const STEP_ICONS: Record<Step, Record<Axis, string>> = {
  stack: { across: 'M2 7h5v6H2zM7 7h5v6H7zM12 7h6v6h-6z', down: 'M7 2h6v5H7zM7 7h6v5H7zM7 12h6v6H7z' },
  dock: { across: 'M9 2v16M11 2v16M4 7h5v6H4zM11 7h5v6h-5z', down: 'M2 9h16M2 11h16M7 4h6v5H7zM7 11h6v5H7z' },
  fill: { across: 'M16 2v16M18 2v16M2 7h14v6H2zM9 10h4M11 8l2 2-2 2', down: 'M2 16h16M2 18h16M7 2h6v14H7zM10 9v4M8 11l2 2 2-2' },
  stretch: { across: 'M10 3h7v5h-7zM2 11h15v5H2zM17 1v18', down: 'M3 10h5v7H3zM11 2h5v15h-5zM1 17h18' },
}
const SWAP_ICON = 'M2 7h6v7H2zM12 7h6v7h-6zM5 5c2-3 8-3 10 0M15 16c-2 3-8 3-10 0'
/** The place of each kind of control among the bar's controls, for the roving tabindex. */
const MEASURE_AT = 1 + EDGES.length
const STEP_AT = MEASURE_AT + MEASURES.length
const SWAP_AT = STEP_AT + STEPS.length * AXES.length
const AXIS_AT = SWAP_AT + 1
const SPACING_AT = AXIS_AT + AXES.length
/** The largest gap the field takes: the slide's width. */
const MAX_GAP = 1600

function spacing(): string {
  return props.fixed ? t('{gap} apart', { gap: props.gap }) : t('evenly')
}

function tooltip(edge: Edge): string {
  return t('{action} {target}', { action: NAMES[edge](), target: TARGETS[props.to]() })
}

function measureTooltip(measure: Measure): string {
  const model = props.to === 'anchor' ? t('as the anchor') : t('as the largest')
  return t('{action} {target}', { action: MEASURE_NAMES[measure](), target: model })
}

/** Swap's name: what it does with two objects, else that it needs two (it stays in the bar, so the arrows find it). */
function swapTooltip(): string {
  return props.count === 2 ? t('Swap the two objects') : t('Swap needs exactly two objects')
}

function axisTooltip(axis: Axis): string {
  // relative to the grid a distribution goes by the selection (D2510), and is named so
  const target = TARGETS[props.to === 'grid' ? 'selection' : props.to]()
  return t('{action} {target}, {spacing}', { action: AXIS_NAMES[axis](), target, spacing: spacing() })
}

/** The control that Tab reaches: the one used last (a roving tabindex), counted among the bar's controls. */
const current = ref(0)
const bar = ref<HTMLElement | null>(null)

function controls(): HTMLElement[] {
  return Array.from(bar.value?.querySelectorAll<HTMLElement>('.control') ?? [])
}

function onFocus(event: FocusEvent) {
  const at = controls().indexOf(event.target as HTMLElement)
  if (at >= 0) current.value = at
}

function onKey(event: KeyboardEvent) {
  // in the gap field the arrows and Home and End are the field's: they move its caret and change its number
  if (event.target instanceof HTMLInputElement) return
  const all = controls()
  const last = all.length - 1
  const step: Record<string, number> = { ArrowRight: current.value + 1, ArrowLeft: current.value - 1, Home: 0, End: last }
  if (!(event.key in step)) return
  event.preventDefault()
  current.value = Math.min(Math.max(step[event.key]!, 0), last)
  all[current.value]?.focus()
}

function onGap(event: Event) {
  const gap = Math.round(Number((event.target as HTMLInputElement).value))
  if (Number.isFinite(gap)) emit('gap', Math.min(Math.max(gap, 0), MAX_GAP))
}

/** The button pointed at, and the one focused: a preview shows the first, else the second (the same on focus as on
 *  hover). */
const hovered = ref<Arrangement | null>(null)
const focused = ref<Arrangement | null>(null)
watch([hovered, focused], ([h, f]) => emit('preview', h ?? f))

/** Each step along each direction, in the order the bar shows them. */
const STEP_BUTTONS = STEPS.flatMap((step) => AXES.map((axis) => ({ step, axis })))
</script>

<template>
  <div ref="bar" class="arrange" role="toolbar" :aria-label="t('Arrange')" data-testid="arrange-bar" @keydown="onKey" @focusin="onFocus" @pointerdown.stop>
    <select
      class="to control"
      :value="to"
      :tabindex="current === 0 ? 0 : -1"
      :aria-label="t('Align relative to')"
      data-testid="arrange-to"
      @change="emit('to', ($event.target as HTMLSelectElement).value as AlignTo)"
    >
      <option v-for="c in ALIGN_TO" :key="c" :value="c">{{ TARGETS[c]() }}</option>
    </select>
    <button
      v-for="(edge, i) in EDGES"
      :key="edge"
      type="button"
      class="icon control"
      :tabindex="current === i + 1 ? 0 : -1"
      :title="tooltip(edge)"
      :aria-label="tooltip(edge)"
      :data-edge="edge"
      @focus="focused = { edge }"
      @blur="focused = null"
      @pointerenter="hovered = { edge }"
      @pointerleave="hovered = null"
      @click="emit('align', edge)"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="ICONS[edge]" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
    <span class="rule" aria-hidden="true" />
    <button
      v-for="(measure, i) in MEASURES"
      :key="measure"
      type="button"
      class="icon control"
      :tabindex="current === MEASURE_AT + i ? 0 : -1"
      :title="measureTooltip(measure)"
      :aria-label="measureTooltip(measure)"
      :data-measure="measure"
      @focus="focused = { measure }"
      @blur="focused = null"
      @pointerenter="hovered = { measure }"
      @pointerleave="hovered = null"
      @click="emit('size', measure)"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="MEASURE_ICONS[measure]" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
    <span class="rule" aria-hidden="true" />
    <button
      v-for="(b, i) in STEP_BUTTONS"
      :key="`${b.step}:${b.axis}`"
      type="button"
      class="icon control"
      :tabindex="current === STEP_AT + i ? 0 : -1"
      :title="STEP_NAMES[b.step][b.axis]()"
      :aria-label="STEP_NAMES[b.step][b.axis]()"
      :data-step="b.step"
      :data-axis="b.axis"
      @focus="focused = b"
      @blur="focused = null"
      @pointerenter="hovered = b"
      @pointerleave="hovered = null"
      @click="emit('step', b.step, b.axis)"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="STEP_ICONS[b.step][b.axis]" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
    <button
      type="button"
      class="icon control"
      :tabindex="current === SWAP_AT ? 0 : -1"
      :title="swapTooltip()"
      :aria-label="swapTooltip()"
      :aria-disabled="count !== 2"
      data-swap
      @focus="focused = { swap: true }"
      @blur="focused = null"
      @pointerenter="hovered = { swap: true }"
      @pointerleave="hovered = null"
      @click="emit('swap')"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="SWAP_ICON" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
    <span class="rule" aria-hidden="true" />
    <button
      v-for="(axis, i) in AXES"
      :key="axis"
      type="button"
      class="icon control"
      :tabindex="current === AXIS_AT + i ? 0 : -1"
      :title="axisTooltip(axis)"
      :aria-label="axisTooltip(axis)"
      :data-axis="axis"
      data-distribute
      @focus="focused = { axis }"
      @blur="focused = null"
      @pointerenter="hovered = { axis }"
      @pointerleave="hovered = null"
      @click="emit('distribute', axis)"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="AXIS_ICONS[axis]" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
    <select
      class="spacing control"
      :value="fixed ? 'fixed' : 'even'"
      :tabindex="current === SPACING_AT ? 0 : -1"
      :aria-label="t('Spacing')"
      data-testid="arrange-spacing"
      @change="emit('fixed', ($event.target as HTMLSelectElement).value === 'fixed')"
    >
      <option value="even">{{ t('evenly') }}</option>
      <option value="fixed">{{ t('fixed gap') }}</option>
    </select>
    <input
      v-if="fixed"
      class="gap control"
      type="number"
      min="0"
      :max="MAX_GAP"
      step="1"
      inputmode="numeric"
      :value="gap"
      :tabindex="current === SPACING_AT + 1 ? 0 : -1"
      :aria-label="t('Gap in slide units')"
      data-testid="arrange-gap"
      @change="onGap"
    >
    <span class="sr-only" role="status" data-testid="arrange-said">{{ said }}</span>
  </div>
</template>

<style scoped>
.arrange {
  position: absolute;
  z-index: 6;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 4px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 2px 8px color-mix(in srgb, var(--ink) 14%, transparent);
  flex-wrap: wrap;
  row-gap: 2px;
}
.to,
.spacing,
.gap {
  height: 28px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--paper);
  color: var(--ink);
  font: 13px var(--font-ui);
}
.to {
  margin-right: 4px;
}
.spacing {
  margin-left: 2px;
}
.gap {
  width: 64px;
  padding: 0 4px;
}
.rule {
  width: 1px;
  height: 20px;
  margin: 0 4px;
  background: var(--line);
}
.icon {
  width: 30px;
  height: 28px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.icon:hover,
.icon:focus-visible {
  background: var(--app-soft);
}
.icon[aria-disabled='true'] {
  opacity: 0.45;
}
</style>
