<script setup lang="ts">
// Server settings ▸ Documents (E3.15 S8, #711; mock e3-15-s8-documents-1-page, agreed 2026-12-09). Two parts: what the
// server keeps (how many documents against Maximum documents, their size on disk, the free disk, by app and the
// largest), and what runs now (each open document's process, the documents held closed with Open again…, and the
// limits of the processes). What runs now is read again every few seconds while the page is shown, never while the
// tab is hidden. Maximum documents and the limits are drafts, each saved with its own button.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { adminApi, AdminApiError, type DocumentsInUse, type DocumentsKept, type HeldDocument, type ServerSettingsView } from '~/lib/admin-api'
import { FIRST_ROWS, heldCount, lastEndWords, limitsChanged, MEMORY_WARN, memoryShare, READ_EVERY_MS, stateWords, type Limits } from '~/lib/admin-documents'
import { currentLocale } from '~/lib/locale'
import { ago, clock, dayAndClock } from '~/lib/people'
import { sizeWords } from '~/lib/sizes'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ token: string }>()
/** How many documents are held closed, for the count on the sidebar. */
const emit = defineEmits<{ held: [count: number] }>()

const settings = ref<ServerSettingsView | null>(null)
const kept = ref<DocumentsKept | null>(null)
const inUse = ref<DocumentsInUse | null>(null)
const readAt = ref('')
const loading = ref(true)
const loadError = ref('')
const showAll = ref(false)

function failed(e: unknown): string {
  return e instanceof AdminApiError ? e.message : t('Could not reach the server.')
}

const APP_NAMES: Record<string, () => string> = {
  composes: () => t('Composes'),
  computes: () => t('Computes'),
  creates: () => t('Creates'),
}
function appName(app: string): string {
  return APP_NAMES[app]?.() ?? app
}

// ---- reading -------------------------------------------------------------------------------------------------------
async function readInUse() {
  try {
    inUse.value = await adminApi.documentsInUse(props.token)
    readAt.value = clock(new Date().toISOString(), currentLocale())
    emit('held', heldCount(inUse.value))
  } catch (e) {
    loadError.value = failed(e)
  }
}

let timer: ReturnType<typeof setInterval> | undefined
function readWhileShown() {
  if (document.visibilityState === 'visible') void readInUse()
}

onMounted(async () => {
  try {
    const [s, k] = await Promise.all([adminApi.getSettings(props.token), adminApi.documentsKept(props.token)])
    settings.value = s
    kept.value = k
    takeSaved(s)
    await readInUse()
  } catch (e) {
    loadError.value = failed(e)
  } finally {
    loading.value = false
  }
  timer = setInterval(readWhileShown, READ_EVERY_MS)
  document.addEventListener('visibilitychange', readWhileShown)
})
onUnmounted(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', readWhileShown)
})

// ---- kept ----------------------------------------------------------------------------------------------------------
const maxDocuments = ref(1000)
const maxBusy = ref(false)
const maxError = ref('')
async function saveMax() {
  maxBusy.value = true
  maxError.value = ''
  try {
    settings.value = await adminApi.setMaxDocuments(props.token, maxDocuments.value)
    kept.value = await adminApi.documentsKept(props.token)
  } catch (e) {
    maxError.value = failed(e)
  } finally {
    maxBusy.value = false
  }
}
const keptShare = computed(() => (kept.value && kept.value.max_documents ? Math.min(1, kept.value.documents / kept.value.max_documents) : 0))
const diskUsed = computed(() => (kept.value?.disk ? 1 - kept.value.disk.free / kept.value.disk.total : 0))

// ---- in use --------------------------------------------------------------------------------------------------------
const rows = computed(() => {
  const all = inUse.value?.documents ?? []
  return showAll.value ? all : all.slice(0, FIRST_ROWS)
})
const capMib = computed(() => settings.value?.processes.memory_mib ?? 0)

const toReopen = ref<HeldDocument | null>(null)
const reopenError = ref('')
async function confirmReopen() {
  const held = toReopen.value
  if (!held) return
  reopenError.value = ''
  try {
    await adminApi.reopenDocument(props.token, held.app, held.id)
    toReopen.value = null
    await readInUse()
  } catch (e) {
    reopenError.value = failed(e)
  }
}

// ---- limits --------------------------------------------------------------------------------------------------------
const saved = ref<Limits>({ most_open: 50, stall_log_seconds: 5, stall_kill_seconds: 120, memory_mib: 4096 })
const draft = ref<Limits>({ ...saved.value })
const limitsBusy = ref(false)
const limitsError = ref('')
function takeSaved(s: ServerSettingsView) {
  maxDocuments.value = s.max_documents
  saved.value = { most_open: s.most_open_documents, ...s.processes }
  draft.value = { ...saved.value }
}
const changed = computed(() => limitsChanged(draft.value, saved.value))
async function saveLimits() {
  limitsBusy.value = true
  limitsError.value = ''
  try {
    const { most_open, ...processes } = draft.value
    let s = settings.value!
    if (Number(most_open) !== saved.value.most_open) s = await adminApi.setMostOpenDocuments(props.token, Number(most_open))
    s = await adminApi.setProcesses(props.token, {
      stall_log_seconds: Number(processes.stall_log_seconds),
      stall_kill_seconds: Number(processes.stall_kill_seconds),
      memory_mib: Number(processes.memory_mib),
    })
    settings.value = s
    takeSaved(s)
    await readInUse()
  } catch (e) {
    limitsError.value = failed(e)
  } finally {
    limitsBusy.value = false
  }
}
</script>

<template>
  <div v-if="!loading && settings && kept" class="documents">
    <h1>{{ t('Documents') }}</h1>
    <p class="lead">{{ t('What this server keeps, and what runs right now.') }}</p>
    <p v-if="loadError" class="error" role="alert">{{ loadError }}</p>

    <!-- what the server keeps -->
    <section :aria-label="t('Kept on this server')">
      <h2>{{ t('Kept on this server') }}</h2>
      <div class="tiles">
        <div class="tile" data-testid="kept-count">
          <div><span class="big">{{ kept.documents }}</span> {{ t('documents') }}</div>
          <div class="sub">{{ t('of at most {n}', { n: kept.max_documents }) }}</div>
          <div class="bar"><span :style="{ width: `${keptShare * 100}%` }" /></div>
        </div>
        <div class="tile" data-testid="kept-bytes">
          <div><span class="big">{{ sizeWords(kept.bytes, t) }}</span> {{ t('on disk') }}</div>
          <div class="sub">{{ kept.disk ? t('journals, history and pictures') : t('documents are kept in memory') }}</div>
        </div>
        <div v-if="kept.disk" class="tile" data-testid="kept-disk">
          <div><span class="big">{{ sizeWords(kept.disk.free, t) }}</span> {{ t('free on the disk') }}</div>
          <div class="sub">{{ t('of {total}', { total: sizeWords(kept.disk.total, t) }) }}</div>
          <div class="bar"><span :style="{ width: `${diskUsed * 100}%` }" /></div>
        </div>
      </div>

      <table class="table">
        <thead>
          <tr><th>{{ t('App') }}</th><th>{{ t('Documents') }}</th><th>{{ t('On disk') }}</th><th>{{ t('Last changed') }}</th></tr>
        </thead>
        <tbody>
          <tr v-for="app in kept.apps" :key="app.app" :data-app="app.app">
            <td>{{ appName(app.app) }}</td>
            <td>{{ app.documents }}</td>
            <td>{{ kept.disk ? sizeWords(app.bytes, t) : '—' }}</td>
            <td class="muted">{{ app.modified ? ago(app.modified) : '—' }}</td>
          </tr>
        </tbody>
      </table>
      <p v-if="kept.largest.length" class="largest">
        <strong>{{ t('Largest:') }}</strong>
        <span v-for="(doc, i) in kept.largest" :key="`${doc.app}/${doc.id}`" class="muted">{{ i ? ' · ' : ' ' }}{{ doc.id }} ({{ appName(doc.app) }}) · {{ sizeWords(doc.bytes, t) }}</span>
      </p>

      <form class="max" @submit.prevent="saveMax">
        <label for="max-documents">{{ t('Maximum documents') }}</label>
        <div class="row">
          <input id="max-documents" v-model.number="maxDocuments" type="number" min="1" class="field mono" >
          <button class="btn" type="submit" :disabled="maxBusy || maxDocuments === settings.max_documents">{{ t('Save') }}</button>
        </div>
        <p class="hint">{{ t('A request to make a document beyond this number is refused before anything is written.') }}</p>
        <p v-if="maxError" class="error" role="alert">{{ maxError }}</p>
      </form>
    </section>

    <hr >

    <!-- what runs now -->
    <section :aria-label="t('In use now')">
      <div class="heading">
        <h2>{{ t('In use now') }}</h2>
        <span v-if="inUse?.separate" class="muted small" role="status">{{ t('Updated every 5 seconds · {time}', { time: readAt }) }}</span>
      </div>

      <p v-if="inUse && !inUse.separate" class="summary" data-testid="one-process">{{ t('This server runs every document in its own process; there is nothing to watch here.') }}</p>
      <template v-else-if="inUse">
        <p class="summary">
          {{ t('{n} document processes', { n: inUse.documents.length }) }}
          <template v-if="inUse.memory !== null"> · {{ t('{size} memory', { size: sizeWords(inUse.memory, t) }) }}</template>
          <template v-if="inUse.most_open"> · {{ t('at most {n} open at once', { n: inUse.most_open }) }}</template>
          <span v-if="inUse.held.length" class="pill bad">{{ t('{n} held closed', { n: inUse.held.length }) }}</span>
        </p>

        <div v-for="held in inUse.held" :key="`${held.app}/${held.id}`" class="held" data-testid="held" role="group" :aria-label="held.id">
          <div class="held-text">
            <div class="held-name"><strong>{{ held.id }}</strong> <span class="muted">· {{ appName(held.app) }}</span> <span class="pill bad">{{ t('Held closed') }}</span></div>
            <p class="bad-text">{{ t('Its process ended 3 times in 5 minutes; the last time {how}.', { how: lastEndWords(held.last_end, t) }) }}</p>
            <p class="muted">{{ t('Held closed since {when}. People who open it read: “This document cannot be opened right now; the administrator has been told.”', { when: dayAndClock(held.since) }) }}</p>
          </div>
          <button class="btn danger-outline" type="button" @click="toReopen = held">{{ t('Open again…') }}</button>
        </div>

        <table v-if="inUse.documents.length" class="table running">
          <thead>
            <tr><th>{{ t('Document') }}</th><th>{{ t('App') }}</th><th>{{ t('People') }}</th><th>{{ t('State') }}</th><th>{{ t('Memory') }}</th><th class="num">{{ t('Died') }}</th></tr>
          </thead>
          <tbody>
            <tr v-for="row in rows" :key="`${row.app}/${row.id}`" :data-document="row.id">
              <td>{{ row.id }}</td>
              <td class="muted">{{ appName(row.app) }}</td>
              <td>{{ row.people }}</td>
              <td><span class="pill" :class="stateWords(row, t).tone">{{ stateWords(row, t).label }}</span></td>
              <td>
                <template v-if="row.memory !== null">
                  <span v-if="memoryShare(row, capMib) !== null" class="bar inline" :class="{ warn: memoryShare(row, capMib)! > MEMORY_WARN }"><span :style="{ width: `${memoryShare(row, capMib)! * 100}%` }" /></span>
                  <span class="muted">{{ sizeWords(row.memory, t) }}</span>
                </template>
                <span v-else class="muted">—</span>
              </td>
              <td class="num" :class="{ warn: row.deaths }">{{ row.deaths }}</td>
            </tr>
          </tbody>
        </table>
        <p v-else class="muted">{{ t('No document is open now.') }}</p>
        <div class="below">
          <button v-if="!showAll && inUse.documents.length > FIRST_ROWS" class="link" type="button" @click="showAll = true">{{ t('Show all {n}…', { n: inUse.documents.length }) }}</button>
          <span class="muted small">{{ t('“Died” counts the last 5 minutes; three hold a document closed.') }}</span>
        </div>
      </template>

      <h3>{{ t('Limits') }}</h3>
      <form class="limits" @submit.prevent="saveLimits">
        <label>
          <span>{{ t('At most open at once') }}</span>
          <span class="unit-field"><input v-model.number="draft.most_open" type="number" min="1" class="field mono" ><span class="unit">{{ t('documents') }}</span></span>
          <span class="hint">{{ t('Past it, the idle document unused longest is put away first.') }}</span>
        </label>
        <label>
          <span>{{ t('Memory per document') }}</span>
          <span class="unit-field"><input v-model.number="draft.memory_mib" type="number" min="0" class="field mono" ><span class="unit">MiB</span></span>
          <span class="hint">{{ t('Past it, the document ends; it starts again on the next visit. 0: no limit.') }}</span>
        </label>
        <label>
          <span>{{ t('Log a document that does not answer after') }}</span>
          <span class="unit-field"><input v-model.number="draft.stall_log_seconds" type="number" min="1" class="field mono" ><span class="unit">{{ t('seconds') }}</span></span>
          <span class="hint">{{ t('A line in the log, nothing more.') }}</span>
        </label>
        <label>
          <span>{{ t('Stop it and start it again after') }}</span>
          <span class="unit-field"><input v-model.number="draft.stall_kill_seconds" type="number" min="2" class="field mono" ><span class="unit">{{ t('seconds') }}</span></span>
          <span class="hint">{{ t('The watchdog: the people in it connect again.') }}</span>
        </label>
        <div class="save">
          <p v-if="limitsError" class="error" role="alert">{{ limitsError }}</p>
          <span class="muted small">{{ t('Takes effect for documents opened from now on.') }}</span>
          <button class="btn primary" type="submit" :disabled="limitsBusy || !changed">{{ t('Save') }}</button>
        </div>
      </form>
    </section>

    <Modal v-if="toReopen" :title="t('Open {name} again', { name: toReopen.id })" :width="480" @close="toReopen = null">
      <p>{{ t('Its journal is read again when somebody opens it, and may end its process again. After three more ends in five minutes it is held closed again.') }}</p>
      <p v-if="reopenError" class="error" role="alert">{{ reopenError }}</p>
      <div class="buttons">
        <button class="btn danger" type="button" @click="confirmReopen">{{ t('Open again') }}</button>
        <button class="btn" type="button" @click="toReopen = null">{{ t('Cancel') }}</button>
      </div>
    </Modal>
  </div>
  <AdminPageState v-else :loading="loading" :error="loadError" />
</template>

<style scoped>
h1 {
  margin: 0 0 4px;
  font: 500 23px/1.3 var(--font-display);
}
h2 {
  margin: 22px 0 10px;
  font: 500 17px var(--font-display);
}
h3 {
  margin: 22px 0 8px;
  font: 500 15px var(--font-display);
}
hr {
  border: none;
  border-top: 1px solid var(--line-field);
  margin: 26px 0 0;
}
.lead {
  margin: 0 0 8px;
  font-size: 13.5px;
  color: var(--muted);
}
.muted {
  color: var(--muted);
}
.small {
  font-size: 12px;
}
.tiles {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 12px;
  margin-bottom: 16px;
}
.tile {
  padding: 12px 14px;
  border: 1px solid var(--line-field);
  border-radius: 10px;
  background: var(--surface);
  font-size: 12.5px;
  color: var(--muted);
}
.big {
  font: 600 21px var(--font-display);
  color: var(--text);
}
.sub {
  margin-top: 4px;
  font-size: 12px;
}
.bar {
  display: block;
  height: 6px;
  margin-top: 10px;
  border-radius: 3px;
  background: var(--line);
  overflow: hidden;
}
.bar > span {
  display: block;
  height: 100%;
  border-radius: 3px;
  background: var(--iris);
}
.bar.inline {
  display: inline-block;
  width: 52px;
  margin: 0 8px 0 0;
  vertical-align: middle;
}
.bar.warn > span {
  background: var(--apricot);
}
.table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
}
.table th {
  padding: 8px 10px;
  background: var(--page);
  color: var(--muted);
  font: 600 10.5px var(--font-ui);
  letter-spacing: 0.04em;
  text-align: left;
  text-transform: uppercase;
}
.table td {
  padding: 9px 10px;
  border-bottom: 1px solid var(--line);
}
.num {
  text-align: right;
}
td.warn {
  color: var(--apricot-text, var(--apricot));
  font-weight: 600;
}
.largest {
  margin: 12px 0;
  font-size: 12.5px;
}
.max label,
.limits label > span:first-child {
  display: block;
  font: 500 12.5px var(--font-ui);
  margin-bottom: 6px;
}
.row {
  display: flex;
  gap: 8px;
}
.field {
  width: 160px;
  padding: 7px 10px;
  border-radius: 7px;
  border: 1px solid var(--line-field);
  background: var(--surface);
  color: var(--text);
}
.hint {
  display: block;
  margin: 6px 0 0;
  font-size: 12px;
  color: var(--muted);
}
.heading {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
}
.summary {
  font: 500 13px var(--font-ui);
}
.pill {
  display: inline-block;
  margin-left: 8px;
  padding: 2px 9px;
  border-radius: 10px;
  font: 500 11.5px var(--font-ui);
}
td .pill {
  margin-left: 0;
}
.pill.good {
  background: color-mix(in srgb, var(--teal) 14%, var(--surface));
  color: var(--teal);
}
.pill.warn {
  background: color-mix(in srgb, var(--apricot) 18%, var(--surface));
  color: var(--text);
}
.pill.quiet {
  background: var(--line);
  color: var(--muted);
}
.pill.busy {
  background: var(--app-soft);
  color: var(--app-text);
}
.pill.bad {
  background: color-mix(in srgb, var(--rose) 14%, var(--surface));
  color: var(--bad-text);
}
.held {
  display: flex;
  gap: 16px;
  align-items: flex-end;
  margin: 10px 0 14px;
  padding: 12px 16px;
  border: 1px solid color-mix(in srgb, var(--rose) 40%, var(--surface));
  border-radius: 10px;
  background: color-mix(in srgb, var(--rose) 5%, var(--surface));
}
.held-text {
  flex: 1;
  font-size: 12.5px;
}
.held-text p {
  margin: 6px 0 0;
}
.bad-text {
  color: var(--bad-text);
}
.btn.danger-outline {
  flex: none;
  border: 1px solid var(--bad-text);
  color: var(--bad-text);
  background: var(--surface);
}
.below {
  display: flex;
  justify-content: space-between;
  margin-top: 8px;
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--iris);
  font: 500 13px var(--font-ui);
  cursor: pointer;
}
.limits {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px 24px;
}
.unit-field {
  display: flex;
  align-items: center;
  gap: 8px;
}
.unit-field .field {
  flex: 1;
}
.unit {
  font-size: 12px;
  color: var(--muted);
}
.save {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
}
.buttons {
  display: flex;
  gap: 10px;
}
.error {
  color: var(--bad-text);
  margin: 6px 0 0;
}
.mono {
  font-family: var(--font-mono);
}
</style>
