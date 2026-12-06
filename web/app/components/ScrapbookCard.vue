<script setup lang="ts">
// The card of the note selected in the scrapbook (D1117, D2101): its picture, its text (kept as she types), when it was
// made and shared, its places with Go (a lost one said so, D1108), and ＋ Place, Share into document, Move to…, Remove.
// The same card wherever the note is listed: in a folder, in what a search found, among the notes pinned to a place.
import type { ScrapbookFolder, ScrapbookNote, ScrapbookPin } from '~/lib/scrapbook'
import { useI18n } from '~/lib/i18n'

defineProps<{
  note: ScrapbookNote
  draft: string
  /** Its picture as an address an `<img>` shows, once it has come. */
  picture: string | null
  folders: ScrapbookFolder[]
  alive: (pin: ScrapbookPin) => boolean
  label: (pin: ScrapbookPin) => string
  /** The app can take her to a place (it has a host). */
  canGo: boolean
  when: (iso: string) => string
}>()
const emit = defineEmits<{
  'update:draft': [text: string]
  typed: []
  save: []
  pin: []
  share: []
  unpin: [pin: ScrapbookPin]
  go: [pin: ScrapbookPin]
  move: [folder: string | null]
  remove: []
}>()
const { t } = useI18n()

function onInput(event: Event) {
  emit('update:draft', (event.target as HTMLTextAreaElement).value)
  emit('typed')
}
</script>

<template>
  <div class="card" data-testid="scrapbook-card">
    <img v-if="picture" :src="picture" :alt="note.text || t('Picture note')">
    <textarea :value="draft" class="text" rows="4" :aria-label="t('Text of the note')" @input="onInput" @blur="emit('save')" />
    <p class="meta">{{ t('Made {time}', { time: when(note.made) }) }}<template v-if="note.shared"> · {{ t('shared on {time}', { time: when(note.shared) }) }}</template></p>
    <div v-if="note.pins.length" class="places">
      <p class="facet">{{ t('PLACES') }} <span>{{ note.pins.length }}</span></p>
      <p v-for="spot in note.pins" :key="`${spot.element}|${spot.quote ?? ''}`" class="place" :class="{ lost: !alive(spot) }">
        <span class="ring" aria-hidden="true" />
        <span class="grow">{{ label(spot) }}<template v-if="!alive(spot)"> · {{ t('place lost') }}</template></span>
        <button v-if="alive(spot) && canGo" type="button" class="link" @click="emit('go', spot)">{{ t('Go') }}</button>
        <button type="button" class="link" :aria-label="t('Take this pin off')" @click="emit('unpin', spot)">✕</button>
      </p>
    </div>
    <div class="actions">
      <button type="button" class="pill" @click="emit('pin')">{{ t('＋ Place') }}</button>
      <button type="button" class="pill" @click="emit('share')">{{ t('Share into document') }}</button>
      <label class="pill move">
        <span class="sr-only">{{ t('Move to…') }}</span>
        <select :value="note.folder ?? ''" :aria-label="t('Move to…')" @change="emit('move', ($event.target as HTMLSelectElement).value || null)">
          <option value="">{{ t('Inbox') }}</option>
          <option v-for="f in folders" :key="f.id" :value="f.id">{{ f.name }}</option>
        </select>
      </label>
      <button type="button" class="pill" @click="emit('remove')">{{ t('Remove') }}</button>
    </div>
  </div>
</template>

<style scoped>
.card {
  margin: 4px 0 8px;
  padding: 10px 12px;
  border: 2px solid var(--iris);
  border-radius: 10px;
  display: grid;
  gap: 8px;
}
.card img {
  max-width: 100%;
  border-radius: 6px;
}
.text {
  width: 100%;
  box-sizing: border-box;
  border: 0;
  resize: vertical;
  font: inherit;
  color: var(--text);
  background: none;
}
.meta {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}
.facet {
  margin: 0;
  font-size: 11px;
  letter-spacing: 0.08em;
  color: var(--muted);
}
.facet span {
  color: var(--iris);
}
.place {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
}
.place.lost .grow {
  color: var(--muted);
  font-style: italic;
}
.ring {
  width: 9px;
  height: 9px;
  border: 1.4px solid var(--iris);
  border-radius: 50%;
}
.grow {
  flex: 1;
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.pill {
  border: 1px solid var(--line-field, var(--line));
  border-radius: 999px;
  padding: 2px 10px;
  background: none;
  font: inherit;
  font-size: 12px;
  color: var(--text);
  cursor: pointer;
}
.pill.move select {
  border: 0;
  background: none;
  font: inherit;
  color: inherit;
}
.link {
  border: 0;
  background: none;
  padding: 0;
  font: inherit;
  color: var(--iris);
  font-weight: 600;
  cursor: pointer;
}
.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
