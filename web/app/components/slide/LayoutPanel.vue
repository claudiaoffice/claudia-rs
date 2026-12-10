<script setup lang="ts">
// The panel beside a layout open in the editor (E10.27, mocks B, F, G): the selected placeholder's purpose label, the
// styles its words and its box take and its hint (a picture's has neither words nor hint, D1542); adding a placeholder;
// and Make placeholder for a free text box or picture. A purpose another placeholder has is refused in the field, in
// words, before anything is sent; Escape puts the old label back.
import { computed, ref, watch } from 'vue'
import { insertFrame } from '~/lib/geometry'
import { PLACEHOLDER_KINDS, canBePlaceholder, markedSaid, purposeOf, purposeRefused, type PlaceholderKind } from '~/lib/layout-editor'
import type { SlideSession } from '~/lib/slide-session'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{ session: SlideSession }>()
const { t } = useI18n()
const session = props.session
const state = session.state

const layout = computed(() => state.editing?.layout ?? '')
const selected = computed(() => (state.selected ? state.objects[state.selected] : undefined))
const placeholder = computed(() => (selected.value && purposeOf(selected.value) ? selected.value : undefined))
const isPicture = computed(() => placeholder.value?.kind === 'image')
const readonly = computed(() => session.readOnly)

const stylesOf = (kind: string) => Object.values(state.styles).filter((s) => s.kind === kind && !s.hidden)
const wordStyles = computed(() => stylesOf('paragraph'))
const boxStyles = computed(() => stylesOf('box'))

// -- the purpose label: checked as it is typed, written on Enter or on leaving the field
const purpose = ref('')
const hint = ref('')
const writing = ref<'purpose' | 'hint' | null>(null)
watch(
  () => [placeholder.value?.id, purposeOf(placeholder.value), placeholder.value?.paragraph?.text] as const,
  ([, now, words]) => {
    if (writing.value !== 'purpose') purpose.value = now
    if (writing.value !== 'hint') hint.value = words ?? ''
  },
  { immediate: true },
)
const others = computed(() =>
  session
    .slideObjects(layout.value)
    .filter((o) => o.id !== placeholder.value?.id)
    .map(purposeOf)
    .filter(Boolean),
)
const refused = computed(() => (writing.value === 'purpose' && placeholder.value ? purposeRefused(purpose.value, others.value) : null))
async function commitPurpose() {
  const o = placeholder.value
  writing.value = null
  if (!o || purpose.value.trim() === purposeOf(o)) return
  if (purposeRefused(purpose.value, others.value) || !(await session.setPurpose(o.id, purpose.value))) purpose.value = purposeOf(o)
}
async function commitHint() {
  const o = placeholder.value
  writing.value = null
  if (o && hint.value !== (o.paragraph?.text ?? '')) await session.writeWords(o.id, hint.value)
}
function putBack(event: KeyboardEvent) {
  writing.value = null
  purpose.value = purposeOf(placeholder.value)
  hint.value = placeholder.value?.paragraph?.text ?? ''
  ;(event.target as HTMLInputElement).blur()
}
const leave = (event: KeyboardEvent) => (event.target as HTMLInputElement).blur()

function applyStyle(slot: 'words' | 'box', event: Event) {
  const o = placeholder.value
  const style = (event.target as HTMLSelectElement).value
  if (o && style) void session.applyStyle([{ object: o.id }], style, slot)
}

// -- adding and making placeholders
const KIND_WORDS: Record<PlaceholderKind, () => string> = { text: () => t('Text'), list: () => t('List'), picture: () => t('Picture') }
async function add(kind: PlaceholderKind) {
  const count = session.slideObjects(layout.value).length
  await session.addPlaceholder(kind, insertFrame(kind === 'picture' ? 'image' : 'text', null, count))
}
const canMake = computed(() => canBePlaceholder(selected.value))
async function make() {
  const o = selected.value
  if (!o || !canBePlaceholder(o)) return
  const said = markedSaid(o) // what it was is what the sentence is about
  if (await session.makePlaceholder(o.id)) session.notice(said, 'info')
}
</script>

<template>
  <aside class="panel" :aria-label="t('Placeholders')" data-testid="layout-panel">
    <template v-if="placeholder">
      <h3>{{ isPicture ? t('Picture placeholder') : t('Text placeholder') }}</h3>
      <label class="field">
        <span>{{ t('Purpose label') }}</span>
        <input
          v-model="purpose"
          type="text"
          data-testid="placeholder-purpose"
          :readonly="readonly"
          :aria-invalid="!!refused"
          :aria-describedby="refused ? 'purpose-refused' : undefined"
          @focus="writing = 'purpose'"
          @blur="commitPurpose"
          @keydown.enter.prevent="leave"
          @keydown.escape.stop.prevent="putBack"
        >
      </label>
      <p v-if="refused" id="purpose-refused" class="refused" role="alert" data-testid="purpose-refused">{{ refused }}</p>
      <label v-if="!isPicture" class="field">
        <span>{{ t('Words take the style') }}</span>
        <select data-testid="placeholder-words-style" :disabled="readonly" :value="placeholder.paragraph?.style" @change="applyStyle('words', $event)">
          <option v-for="s in wordStyles" :key="s.id" :value="s.id">{{ s.name }}</option>
        </select>
      </label>
      <label class="field">
        <span>{{ t('Box takes the style') }}</span>
        <select data-testid="placeholder-box-style" :disabled="readonly" :value="placeholder.style" @change="applyStyle('box', $event)">
          <option v-for="s in boxStyles" :key="s.id" :value="s.id">{{ s.name }}</option>
        </select>
      </label>
      <label v-if="!isPicture" class="field">
        <span>{{ t('Hint text') }}</span>
        <input
          v-model="hint"
          type="text"
          data-testid="placeholder-hint"
          :readonly="readonly"
          @focus="writing = 'hint'"
          @blur="commitHint"
          @keydown.enter.prevent="leave"
          @keydown.escape.stop.prevent="putBack"
        >
      </label>
      <p v-else class="note">{{ t('A slide’s picture fills the frame and keeps its proportions: it is cut to fill, never stretched.') }}</p>
      <button v-if="!isPicture && !readonly" type="button" class="btn" data-testid="unmark-placeholder" @click="session.unmarkPlaceholder(placeholder.id)">
        {{ t('Make free object') }}
      </button>
    </template>
    <template v-if="!readonly">
      <h3>{{ t('Add placeholder') }}</h3>
      <div class="kinds">
        <button v-for="kind in PLACEHOLDER_KINDS" :key="kind" type="button" class="btn" :data-testid="`add-placeholder-${kind}`" @click="add(kind)">{{ KIND_WORDS[kind]() }}</button>
      </div>
      <p class="note">{{ t('Chart and Table come when those objects exist.') }}</p>
      <button type="button" class="btn" data-testid="make-placeholder" :disabled="!canMake" @click="make">{{ t('Make placeholder') }}</button>
      <p class="note">{{ t('For a free text box or picture you put on the layout.') }}</p>
    </template>
  </aside>
</template>

<style scoped>
.panel {
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 15rem;
  flex: none;
  padding: 10px 12px;
  border-left: 1px solid var(--line);
  background: var(--surface);
  overflow-x: hidden;
  overflow-y: auto;
}
h3 {
  margin: 8px 0 2px;
  font-size: 0.95em;
}
.field {
  display: flex;
  flex-direction: column;
  gap: 2px;
  color: var(--muted);
  font-size: 0.85em;
}
.field input,
.field select {
  box-sizing: border-box;
  width: 100%;
  min-width: 0;
  color: var(--text);
  font-size: 1.1em;
}
.kinds {
  display: flex;
  gap: 6px;
}
.note {
  margin: 0;
  color: var(--muted);
  font-size: 0.8em;
}
.refused {
  margin: 0;
  color: var(--danger);
  font-size: 0.85em;
}
</style>
