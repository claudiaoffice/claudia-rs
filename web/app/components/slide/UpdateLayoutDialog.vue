<script setup lang="ts">
// The preview of Update layout · n slides instead (E10.5, mocks E and F in `notes/mockups/creates-layouts-preview.svg`):
// every slide the update reaches, before or after, the frames that change outlined, the counts in sentences, and a list
// that says the same in words for whoever does not see the thumbnails (BITV). It changes nothing; Update makes the change
// in one step, Cancel leaves the deck as it is.
import { computed, onMounted, ref } from 'vue'
import type { FrozenDeck } from '~/lib/frozen'
import { SLIDE_H, SLIDE_W } from '~/lib/geometry'
import { afterObjects, outlined, previewSaid, slideSaid, type Preview } from '~/lib/layout-preview'
import type { SlideSession } from '~/lib/slide-session'
import { useI18n } from '~/lib/i18n'
import Modal from '~/components/ui/Modal.vue'
import SlideView from '~/components/slide/SlideView.vue'

const props = defineProps<{ session: SlideSession; preview: Preview }>()
const emit = defineEmits<{ close: []; updated: [] }>()
const { t } = useI18n()
const session = props.session
const state = session.state

const showing = ref<'before' | 'after'>('after')
const asList = ref(false)
const busy = ref(false)
const first = ref<HTMLButtonElement | null>(null)
onMounted(() => first.value?.focus())

const title = computed(() => t('Update layout “{name}” for {n} slides', { name: props.preview.layout, n: props.preview.slides.length }))
const said = computed(() => previewSaid(props.preview))
const label = (slide: string) => {
  const index = state.slides.findIndex((s) => s.id === slide)
  return `${index + 1} · ${session.slideLabel(slide, index)}`
}

/** The slides as drawn before and after, in one frozen deck each, keyed by slide. */
function deckOf(when: 'before' | 'after'): FrozenDeck {
  const objects: FrozenDeck['objects'] = {}
  for (const reached of props.preview.slides) {
    const painted = session.paintedObjects(reached.slide)
    objects[reached.slide] = when === 'before' ? painted : afterObjects(painted, reached)
  }
  return { revision: null, slides: [], objects, notes: {}, times: {}, styles: state.styles, shapes: state.shapes, images: state.images, styleModel: state.styleModel ?? null }
}
const decks = computed(() => ({ before: deckOf('before'), after: deckOf('after') }))
const pct = (v: number, of: number) => `${(v / of) * 100}%`

async function update() {
  if (busy.value) return
  busy.value = true
  const done = await session.updateLayoutInstead()
  busy.value = false
  if (done) emit('updated')
}
</script>

<template>
  <Modal :title="title" :width="820" @close="emit('close')">
    <div class="preview" data-testid="update-preview">
      <div class="top">
        <div class="switch" role="group" :aria-label="t('Show the slides')">
          <button ref="first" type="button" class="btn" :class="{ primary: showing === 'before' }" :aria-pressed="showing === 'before'" data-testid="preview-before" @click="showing = 'before'">{{ t('Before') }}</button>
          <button type="button" class="btn" :class="{ primary: showing === 'after' }" :aria-pressed="showing === 'after'" data-testid="preview-after" @click="showing = 'after'">{{ t('After') }}</button>
        </div>
        <span class="count">{{ t('{n} slides', { n: preview.slides.length }) }}</span>
      </div>
      <ul v-if="!asList" class="grid" :aria-label="showing === 'before' ? t('The slides before') : t('The slides after')">
        <li v-for="reached in preview.slides" :key="reached.slide" class="slide" :data-slide="reached.slide">
          <div class="thumb" role="img" :aria-label="`${label(reached.slide)}: ${slideSaid(reached)}`">
            <SlideView :deck="decks[showing]" :slide="reached.slide" />
            <template v-if="showing === 'after'">
              <span
                v-for="(f, i) in outlined(reached)"
                :key="i"
                class="outline"
                data-testid="preview-outline"
                :style="{ left: pct(f.x, SLIDE_W), top: pct(f.y, SLIDE_H), width: pct(f.w, SLIDE_W), height: pct(f.h, SLIDE_H) }"
              />
            </template>
          </div>
          <span class="caption">{{ label(reached.slide) }}</span>
        </li>
      </ul>
      <ul v-else class="list" data-testid="preview-list">
        <li v-for="reached in preview.slides" :key="reached.slide">{{ label(reached.slide) }}: {{ slideSaid(reached) }}</li>
      </ul>
      <p class="said" data-testid="preview-said">{{ said.join(' · ') }}</p>
      <div class="buttons">
        <button type="button" class="link" data-testid="preview-as-list" :aria-pressed="asList" @click="asList = !asList">{{ asList ? t('Show as thumbnails') : t('Show as list') }}</button>
        <span class="gap" />
        <button type="button" class="btn" @click="emit('close')">{{ t('Cancel') }}</button>
        <button type="button" class="btn primary" data-testid="preview-update" :disabled="busy" @click="update">{{ t('Update {n} slides', { n: preview.slides.length }) }}</button>
      </div>
    </div>
  </Modal>
</template>

<style scoped>
.preview {
  display: grid;
  gap: 12px;
}
.top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.switch {
  display: flex;
  gap: 6px;
}
.count,
.caption {
  color: var(--muted);
  font-size: 12px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(170px, 1fr));
  gap: 12px;
  max-height: 420px;
  overflow-y: auto;
  margin: 0;
  padding: 0;
  list-style: none;
}
.slide {
  display: grid;
  gap: 4px;
}
.thumb {
  position: relative;
  aspect-ratio: 16 / 9;
  border: 1px solid var(--line-field);
  border-radius: 4px;
  overflow: hidden;
}
.outline {
  position: absolute;
  border: 2px dashed var(--app);
  pointer-events: none;
}
.list {
  margin: 0;
  padding-left: 18px;
  max-height: 420px;
  overflow-y: auto;
}
.said {
  margin: 0;
}
.buttons {
  display: flex;
  align-items: center;
  gap: 10px;
}
.gap {
  flex: 1;
}
.link {
  border: 0;
  background: none;
  color: var(--app-text);
  text-decoration: underline;
  padding: 0;
}
</style>
