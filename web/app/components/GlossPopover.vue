<script setup lang="ts">
// A gloss, opened at its words (E17.6, E17.3; D1841, D1851): every gloss that covers the spot, from the word up to the
// paragraph, each with the glasses that left it and its language ("Spelling · German"), what it says, its alternatives
// or the step that takes it (the paragraph gloss's "Set its language to English", E17.7), and "Dismiss here". The
// alternatives are worked out by the server when it opens (spelling's are slow); taking one, or the step, is her own
// edit, a step in the history like her typing. A viewer is offered none (D1840).
//
// Opened from the keyboard (Alt+F7, a tick in the margin) it takes the focus, so that Enter takes the first
// alternative and Esc gives the text back; opened by the pointer it leaves the caret where it is.
import { computed, nextTick, onMounted, ref } from 'vue'
import { actionOf, noteOf, type GlassesStore, type GlossView } from '~/lib/glasses'
import { languageName } from '~/lib/language-data'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{
  glosses: GlossView[]
  x: number
  y: number
  store: GlassesStore
  /** Whether she may change the text: a viewer is offered no alternative to take. */
  canTake: boolean
  /** Opened from the keyboard: the first choice takes the focus. */
  keyboard?: boolean
}>()
const emit = defineEmits<{ take: [gloss: GlossView, words: string]; act: [gloss: GlossView]; dismiss: [gloss: GlossView]; close: [] }>()
const { t, locale } = useI18n()
const panel = ref<HTMLElement | null>(null)

const NAMES: Record<string, () => string> = { spelling: () => t('Spelling') }
const headOf = (g: GlossView) => [NAMES[g.glasses]?.() ?? g.glasses, g.language ? languageName(g.language, locale.value) : ''].filter(Boolean).join(' · ')
const alternativesOf = (g: GlossView) => {
  const found = props.store.state.alternatives[g.id]
  return Array.isArray(found) ? found : []
}
const loading = (g: GlossView) => props.store.state.alternatives[g.id] === 'loading'
const anyChoice = computed(() => props.glosses.length > 0)

onMounted(async () => {
  const asked = props.canTake ? props.glosses.filter((g) => g.alternatives).map((g) => props.store.alternatives(g)) : []
  await Promise.all(asked) // so that the first choice under the focus is the first alternative, once there is one
  if (props.keyboard) {
    await nextTick()
    panel.value?.querySelector<HTMLElement>('button')?.focus()
  }
})
</script>

<template>
  <Popover :x="x" :y="y" :width="300" :label="t('Gloss')" @close="emit('close')">
    <div v-if="anyChoice" ref="panel" class="gloss" data-testid="gloss-popover" role="group" :aria-label="t('Gloss')">
      <section v-for="g in glosses" :key="g.id" class="one">
        <h3>{{ headOf(g) }}</h3>
        <p class="note">{{ noteOf(g, t, locale) }}</p>
        <div v-if="canTake && g.alternatives" class="alternatives">
          <span v-if="loading(g)" class="hint">{{ t('Looking for alternatives…') }}</span>
          <template v-else>
            <button v-for="word in alternativesOf(g)" :key="word" type="button" class="alternative" data-testid="gloss-alternative" @click="emit('take', g, word)">
              {{ word }}
            </button>
            <span v-if="!alternativesOf(g).length" class="hint">{{ t('No alternatives found.') }}</span>
          </template>
        </div>
        <button v-if="canTake && g.action" type="button" class="alternative" data-testid="gloss-action" @click="emit('act', g)">{{ actionOf(g, t, locale) }}</button>
        <button type="button" class="action" data-testid="gloss-dismiss" @click="emit('dismiss', g)">{{ t('Dismiss here') }}</button>
      </section>
      <p class="keys">{{ t('Enter takes · Esc closes · Alt+F7 next') }}</p>
    </div>
  </Popover>
</template>

<style scoped>
.gloss {
  display: grid;
  gap: 10px;
  font-size: 13px;
}
.one + .one {
  border-top: 1px solid var(--line);
  padding-top: 10px;
}
h3 {
  margin: 0 0 4px;
  font: 600 11px var(--font-ui);
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--muted);
}
.note {
  margin: 0 0 8px;
}
.alternatives {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 8px;
}
.alternative {
  padding: 4px 10px;
  border: 1px solid var(--line-field);
  border-radius: 7px;
  background: var(--surface);
  color: var(--text);
  font: 600 13px var(--font-ui);
  cursor: pointer;
}
.alternative:focus-visible,
.action:focus-visible {
  outline: 2px solid var(--ink);
  outline-offset: 1px;
}
.action {
  display: block;
  padding: 2px 0;
  border: 0;
  background: none;
  color: var(--text);
  font: 13px var(--font-ui);
  cursor: pointer;
  text-align: left;
}
.hint {
  color: var(--muted);
  font-size: 12px;
}
.keys {
  margin: 0;
  color: var(--muted);
  font: 11px var(--font-mono);
}
</style>
