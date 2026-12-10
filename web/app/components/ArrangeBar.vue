<script setup lang="ts">
// The arrange bar (E10.37): it floats above the objects selected on a slide and lines them up with the anchor, the
// selection or the slide. A toolbar: Tab reaches it once, the arrow keys move between its controls (BITV). Pointing at a
// button or focusing it asks for a preview of what it does; nothing moves until a click or Enter.
import { ref, watch } from 'vue'
import { ALIGN_TO, EDGES, type AlignTo, type Edge } from '~/lib/arrange'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{
  /** What the objects line up with. */
  to: AlignTo
  /** What the last alignment came to, for a screen reader (the bar's live region). */
  said: string
}>()
const emit = defineEmits<{ align: [edge: Edge]; to: [to: AlignTo]; preview: [edge: Edge | null] }>()

const NAMES: Record<Edge, () => string> = {
  left: () => t('Align left edges'),
  centre: () => t('Align centres'),
  right: () => t('Align right edges'),
  top: () => t('Align tops'),
  middle: () => t('Align middles'),
  bottom: () => t('Align bottoms'),
}
const TARGETS: Record<AlignTo, () => string> = {
  anchor: () => t('to the anchor'),
  selection: () => t('to the selection'),
  slide: () => t('to the slide'),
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

/** The control that Tab reaches: the one used last (a roving tabindex). */
const current = ref(0)
const controls = ref<HTMLElement[]>([])

function tooltip(edge: Edge): string {
  return t('{action} {target}', { action: NAMES[edge](), target: TARGETS[props.to]() })
}

/** The button pointed at, and the one focused: a preview shows the first, else the second (the same on focus as on hover). */
const hovered = ref<Edge | null>(null)
const focused = ref<Edge | null>(null)
watch([hovered, focused], ([h, f]) => emit('preview', h ?? f))

function onKey(event: KeyboardEvent) {
  const last = controls.value.length - 1
  const step: Record<string, number> = { ArrowRight: current.value + 1, ArrowLeft: current.value - 1, Home: 0, End: last }
  if (!(event.key in step)) return
  event.preventDefault()
  current.value = Math.min(Math.max(step[event.key]!, 0), last)
  controls.value[current.value]?.focus()
}

function remember(index: number, el: unknown) {
  if (el instanceof HTMLElement) controls.value[index] = el
}
</script>

<template>
  <div class="arrange" role="toolbar" :aria-label="t('Arrange')" data-testid="arrange-bar" @keydown="onKey" @pointerdown.stop>
    <select
      :ref="(el) => remember(0, el)"
      class="to"
      :value="to"
      :tabindex="current === 0 ? 0 : -1"
      :aria-label="t('Align relative to')"
      data-testid="arrange-to"
      @focus="current = 0"
      @change="emit('to', ($event.target as HTMLSelectElement).value as AlignTo)"
    >
      <option v-for="c in ALIGN_TO" :key="c" :value="c">{{ TARGETS[c]() }}</option>
    </select>
    <button
      v-for="(edge, i) in EDGES"
      :key="edge"
      :ref="(el) => remember(i + 1, el)"
      type="button"
      class="icon"
      :tabindex="current === i + 1 ? 0 : -1"
      :title="tooltip(edge)"
      :aria-label="tooltip(edge)"
      :data-edge="edge"
      @focus="(current = i + 1), (focused = edge)"
      @blur="focused = null"
      @pointerenter="hovered = edge"
      @pointerleave="hovered = null"
      @click="emit('align', edge)"
    >
      <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true"><path :d="ICONS[edge]" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg>
    </button>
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
  white-space: nowrap;
}
.to {
  height: 28px;
  margin-right: 4px;
  border: 1px solid var(--line);
  border-radius: 6px;
  background: var(--paper);
  color: var(--ink);
  font: 13px var(--font-ui);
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
</style>
