<script setup lang="ts">
// The ticks of her glosses in the left margin (E17.6, E17.3; D1851): one beside the line of each glossed word, in the
// colour of the glasses that left it. A tick is the cue that is not colour (BITV 1.4.1), a stop for the keyboard and
// a name for the screen reader ("Spelling gloss: “Adress” is not a German word"); focusing or pressing it opens the
// gloss. Only she sees them: they are drawn from the glosses her own window was sent.
import { computed } from 'vue'
import { isParagraphGloss, noteOf, type GlossView } from '~/lib/glasses'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{
  glosses: GlossView[]
  /** The text's element: the glossed words carry `data-gloss`. */
  host: HTMLElement | null
  /** Changes whenever the text is laid out again, so the ticks move with it. */
  tick: number
}>()
const emit = defineEmits<{ open: [at: { id: string; x: number; y: number }] }>()
const { t, locale } = useI18n()

/** What a screen reader says of a gloss, and its tooltip. */
function spoken(g: GlossView): string {
  const note = noteOf(g, t, locale.value)
  return g.glasses === 'spelling' ? t('Spelling gloss: {note}', { note }) : note
}

const ticks = computed(() => {
  void props.tick
  const host = props.host
  const sheet = host?.offsetParent as HTMLElement | null
  if (!host || !sheet) return []
  const top0 = sheet.getBoundingClientRect().top
  const left = host.offsetLeft - 18
  const seen = new Set<number>()
  return props.glosses.flatMap((g) => {
    // a word's gloss beside its line; a paragraph's (E17.7) along the whole paragraph
    const el = isParagraphGloss(g) ? host.querySelector<HTMLElement>(`[data-paragraph="${CSS.escape(g.paragraph)}"]`) : host.querySelector<HTMLElement>(`[data-gloss="${CSS.escape(g.id)}"]`)
    if (!el) return []
    const r = el.getBoundingClientRect()
    const top = Math.round(r.top - top0)
    const stacked = seen.has(top) // a second gloss on the same line: its tick sits beside the first
    seen.add(top)
    return [{ g, left: stacked ? left - 8 : left, top, height: r.height, at: { x: r.left, y: r.bottom + 4 } }]
  })
})
</script>

<template>
  <div class="ticks">
    <button
      v-for="mark in ticks"
      :key="mark.g.id"
      type="button"
      class="tick"
      :class="`tick-${mark.g.glasses}`"
      contenteditable="false"
      data-testid="gloss-tick"
      :data-gloss="mark.g.id"
      :title="spoken(mark.g)"
      :aria-label="spoken(mark.g)"
      :style="{ left: `${mark.left}px`, top: `${mark.top}px`, height: `${mark.height}px` }"
      @mousedown.prevent
      @focus="emit('open', { id: mark.g.id, ...mark.at })"
      @click="emit('open', { id: mark.g.id, ...mark.at })"
    />
  </div>
</template>

<style scoped>
.ticks {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.tick {
  position: absolute;
  width: 4px;
  min-height: 12px;
  padding: 0;
  border: 0;
  border-radius: 2px;
  background: var(--gloss-spelling);
  cursor: pointer;
  pointer-events: auto;
  z-index: 2;
}
.tick:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 2px;
}
</style>
