<script setup lang="ts">
// Format ▸ Style ▸ Fonts… (E3.13 slice i, `fonts-3-fonts-in-this-document.svg`): under the title the document, the file
// it was imported from and whose fonts lay it out; then one sentence that says whether the
// document looks as it was written, then one row per font its styles ask for, with the status in words and a sign,
// the styles that use it (each opens Edit… for that style) and what it is shown with here. Anyone who can open the
// document sees the list; Replace…, Use this version, the checkbox and the way to the server's fonts are there only
// for editors and owners (a viewer gets no button rather than a greyed one), and so are Add font… (a missing font or a
// stand-in) and Add to server… (a kept font, slice k). Another person's change shows at once:
// the list is asked for again whenever the styles or the pins change. What it says is `lib/fonts-in-document.ts`'s.
import { computed, onMounted, ref, watch } from 'vue'
import type { BaseSession } from '~/lib/base-session'
import { friendlyLabel, manageUrl, resolveOrigin } from '~/lib/connection'
import {
  alwaysKept,
  keptNote,
  megabytes,
  NOTHING_CHECKED,
  printNote,
  rowActions,
  sentence,
  shownWith,
  statusOf,
  subtitle,
  usedByLine,
  useWords,
  type FontRow,
  type FontsInDocument,
} from '~/lib/fonts-in-document'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: BaseSession }>()
const emit = defineEmits<{ close: []; editStyle: [style: string] }>()

const state = props.session.state
const answer = ref<FontsInDocument | null>(null)
const rows = computed(() => answer.value?.fonts ?? [])
const limits = computed(() => (answer.value ?? NOTHING_CHECKED).limits)
const mayChange = computed(() => !props.session.readOnly)
const opened = ref<string | null>(null) // the font whose Used by is open in full
const replacing = ref<FontRow | null>(null)
const adding = ref<FontRow | null>(null) // Add font…
const moving = ref<FontRow | null>(null) // Add to server…

async function load() {
  answer.value = await props.session.fontsInDocument()
}
onMounted(load)
watch(() => state.fontsChanged, load) // another person's change, or one's own, comes as `styles` or `font_pins`

const origin = computed(() => resolveOrigin(state.host, location.protocol, location.host))
const server = computed(() => friendlyLabel(origin.value, state.host || location.host))
const serverFonts = computed(() => `${manageUrl(origin.value)}#fonts`)

function toggle(family: string) {
  opened.value = opened.value === family ? null : family
}
/** The box shows what the document says: after a refusal, it is asked again (a change comes back as `font_pins`). */
async function keepServerFonts(on: boolean) {
  if (!(await props.session.keepServerFonts(on))) await load()
}
function setters(row: FontRow) {
  return row.used_by.filter((u) => u.sets).map((u) => u.name).join(', ')
}
</script>

<template>
  <Modal :title="t('Fonts in this document')" :width="820" @close="emit('close')">
    <p class="under-title" data-testid="fonts-subtitle">{{ subtitle(state.doc, answer?.imported_from ?? null, server) }}</p>
    <p class="sentence" data-testid="fonts-sentence">{{ answer ? (answer.checked ? sentence(rows) : t('This server cannot say which fonts it has.')) : t('Looking at the fonts…') }}</p>
    <table v-if="rows.length" class="fonts" data-testid="fonts-list">
      <caption class="sr-only">{{ t('The fonts the styles of this document ask for') }}</caption>
      <thead>
        <tr>
          <th scope="col">{{ t('Status') }}</th>
          <th scope="col">{{ t('Family') }}</th>
          <th scope="col">{{ t('Used by') }}</th>
          <th scope="col">{{ t('Laid out with') }}</th>
          <th v-if="mayChange" scope="col"><span class="sr-only">{{ t('Actions') }}</span></th>
        </tr>
      </thead>
      <tbody>
        <template v-for="row in rows" :key="row.family">
          <tr :data-font="row.family">
            <td class="status" :class="row.status" data-testid="font-status"><span aria-hidden="true">{{ statusOf(row.status).sign }}</span> {{ statusOf(row.status).words }}</td>
            <th scope="row" class="family"><span :style="{ fontFamily: `'${row.family}'` }">{{ row.family }}</span></th>
            <td class="used">
              <span v-if="opened !== row.family">{{ usedByLine(row) }}</span>
              <button
                v-if="row.used_by.length"
                type="button"
                class="link fold"
                :aria-expanded="opened === row.family"
                :aria-label="t('The styles that use {font}', { font: row.family })"
                data-testid="used-by-toggle"
                @click="toggle(row.family)"
              >{{ opened === row.family ? '▴' : '▾' }}</button>
            </td>
            <td class="shown">
              <span data-testid="font-shown">{{ shownWith(row, limits) }}</span>
              <span v-if="keptNote(row)" class="lacks" data-testid="font-kept-note">{{ keptNote(row) }}</span>
              <span v-if="printNote(row)" class="lacks" data-testid="font-print-note">{{ printNote(row) }}</span>
            </td>
            <td v-if="mayChange">
              <div class="actions">
                <template v-for="action in rowActions(row, mayChange)" :key="action">
                  <button v-if="action === 'replace'" type="button" class="btn" data-testid="replace-font" @click="replacing = row">{{ t('Replace…') }}</button>
                  <button v-else-if="action === 'add-font'" type="button" class="btn" data-testid="add-font" @click="adding = row">{{ t('Add font…') }}</button>
                  <button v-else-if="action === 'add-to-server'" type="button" class="btn" data-testid="add-to-server" @click="moving = row">{{ t('Add to server…') }}</button>
                  <button v-else type="button" class="btn" data-testid="use-this-version" @click="session.useThisVersion(row.family)">{{ t('Use this version') }}</button>
                </template>
              </div>
            </td>
          </tr>
          <tr v-if="opened === row.family" class="uses">
            <td :colspan="mayChange ? 5 : 4">
              <ul :aria-label="t('The styles that use {font}', { font: row.family })" data-testid="used-by">
                <li v-for="use in row.used_by" :key="use.style">
                  <button type="button" class="link strong" :data-style="use.style" @click="emit('editStyle', use.style)">{{ use.name }}</button>
                  <span class="how">{{ useWords(use, row.family) }}</span>
                </li>
              </ul>
              <p class="note">
                {{ row.used_by.length === 1 ? t('1 style.') : t('{n} styles.', { n: row.used_by.length }) }}
                <template v-if="mayChange">{{ t('Replace… would change {styles}; the rest follow.', { styles: setters(row) }) }}</template>
              </p>
            </td>
          </tr>
        </template>
      </tbody>
    </table>
    <section v-if="mayChange && answer?.checked" class="keep">
      <label>
        <input type="checkbox" :checked="answer.keep_server.on" data-testid="keep-server-fonts" @change="keepServerFonts(($event.target as HTMLInputElement).checked)" >
        {{ t('Also keep the fonts this server has') }}
        <span v-if="!answer.keep_server.on && answer.keep_server.cost" class="cost">{{ t('(+{size})', { size: megabytes(answer.keep_server.cost) }) }}</span>
      </label>
      <p class="note">
        {{ alwaysKept(rows, answer.keep_server.kept) }}
        {{ t('Tick this so the document looks the same on any server. A font that may only stay on this server is never kept.') }}
      </p>
    </section>
    <div class="buttons">
      <a v-if="mayChange" class="link server" :href="serverFonts" target="_blank" rel="noopener" data-testid="server-fonts">{{ t('Fonts on {server}…', { server }) }}</a>
      <button class="btn" type="button" @click="emit('close')">{{ t('Close') }}</button>
    </div>
    <ReplaceFontDialog v-if="replacing" :session="session" :replacing="replacing" :rows="rows" :server="server" :origin="origin" @close="replacing = null" />
    <AddFontDialog v-if="adding" :session="session" :row="adding" :server="server" :limits="limits" @close="adding = null" />
    <MoveFontDialog v-if="moving" :session="session" :row="moving" :server="server" @close="moving = null" />
  </Modal>
</template>

<style scoped>
.under-title {
  margin: 0 0 8px;
  color: var(--muted);
  font-size: 12px;
}
.lacks {
  display: block;
  font-size: 12px;
}
.sentence {
  margin: 0 0 12px;
  font-size: 14px;
  line-height: 1.45;
}
.fonts {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}
.fonts thead th {
  text-align: left;
  font-size: 11px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
  padding: 4px 8px;
  border-bottom: 1px solid var(--line);
}
.fonts td,
.fonts tbody th {
  padding: 8px;
  border-bottom: 1px solid var(--line);
  text-align: left;
  vertical-align: middle;
}
.family {
  font-size: 15px;
  font-weight: 400;
}
.status {
  white-space: nowrap;
  font-weight: 600;
}
.shown,
.how,
.note,
.cost {
  color: var(--muted);
}
.actions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
}
.actions .btn,
.link {
  white-space: nowrap; /* a button's label never wraps: the actions cell takes the width its buttons need */
}
.uses ul {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 4px;
}
.uses li {
  display: flex;
  gap: 10px;
  align-items: baseline;
}
.note {
  margin: 6px 0 0;
  font-size: 12px;
}
.keep {
  margin-top: 14px;
}
.keep label {
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 13px;
}
.link {
  border: 0;
  background: none;
  padding: 0;
  color: var(--app-text);
  cursor: pointer;
  font-size: 12px;
}
.link.strong {
  font-weight: 600;
}
.link:hover {
  text-decoration: underline;
}
.buttons {
  display: flex;
  align-items: center;
  gap: 12px;
  justify-content: flex-end;
  margin-top: 16px;
}
.buttons .server {
  margin-right: auto;
  font-size: 13px;
}
</style>
