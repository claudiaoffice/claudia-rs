<script setup lang="ts">
// The flags of a person's pinned notes in the margin of the text (E16.7, D1108): beside each paragraph a note of hers
// is pinned to, the number of such notes. Only she sees them: they are drawn from her own scrapbook, in her window.
// A click on one opens the scrapbook on the notes pinned there.
import { computed } from 'vue'
import type { DocumentWindowSession } from '~/lib/window-session'
import { useI18n } from '~/lib/i18n'
import type { ScrapbookPin } from '~/lib/scrapbook'
import { pinnedIn, scrapbookOf } from '~/lib/scrapbook-store'

const props = defineProps<{
  session: DocumentWindowSession
  /** The text's element: its paragraphs carry `data-paragraph`. */
  host: HTMLElement | null
  /** Changes whenever the text is laid out again, so the flags move with it. */
  tick: number
  alive: (pin: ScrapbookPin) => boolean
}>()
const { t } = useI18n()

const store = scrapbookOf(props.session)

const flags = computed(() => {
  void props.tick
  const host = props.host
  const sheet = host?.offsetParent as HTMLElement | null
  if (!host || !sheet) return []
  const sheetTop = sheet.getBoundingClientRect().top
  const left = host.offsetLeft + host.offsetWidth + 10
  return [...pinnedIn(store.state.book, props.alive)].flatMap(([paragraph, count]) => {
    const el = host.querySelector<HTMLElement>(`[data-paragraph="${CSS.escape(paragraph)}"]`)
    if (!el) return []
    return [{ paragraph, count, left, top: el.getBoundingClientRect().top - sheetTop + 4 }]
  })
})
</script>

<template>
  <div class="flags">
    <button
      v-for="flag in flags"
      :key="flag.paragraph"
      type="button"
      class="flag"
      contenteditable="false"
      data-testid="scrapbook-flag"
      :data-paragraph="flag.paragraph"
      :title="t('{n} of your notes are pinned here', { n: flag.count })"
      :aria-label="t('{n} of your notes are pinned here', { n: flag.count })"
      :style="{ left: `${flag.left}px`, top: `${flag.top}px` }"
      @mousedown.prevent
      @click="store.showPinned(flag.paragraph)"
    >{{ flag.count }}</button>
  </div>
</template>

<style scoped>
.flags {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.flag {
  position: absolute;
  border: 0;
  cursor: pointer;
  min-width: 14px;
  height: 14px;
  padding: 0 3px;
  box-sizing: border-box;
  border-radius: 3px;
  background: var(--iris);
  color: var(--paper);
  font: 600 10px/14px var(--font-ui);
  text-align: center;
  pointer-events: auto;
  z-index: 2;
}
</style>
