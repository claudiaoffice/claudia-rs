<script setup lang="ts">
// Server settings — Writing tools (E17.2, D1856). Which language detector the glasses read words with: Claudia's own
// ones and those of the server's detectors folder, each with its version. Apply takes effect for the next text read,
// with no restart; the files the server left out at start are named with why, so an administrator trying a detector
// of her own sees what went wrong with it.
//
// BITV: the detectors are a radio group with its own legend; the files left out are a list under a heading.
import { onMounted, ref } from 'vue'
import { adminApi, AdminApiError, type ServerSettingsView } from '~/lib/admin-api'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ token: string }>()

const settings = ref<ServerSettingsView | null>(null)
const chosen = ref('')
const busy = ref(false)
const loading = ref(true)
const error = ref('')

function sync(s: ServerSettingsView) {
  settings.value = s
  chosen.value = s.detectors.in_use ?? s.writing.detector
}

onMounted(async () => {
  try {
    sync(await adminApi.getSettings(props.token))
  } catch (e) {
    error.value = e instanceof AdminApiError ? e.message : t('Could not reach the server.')
  } finally {
    loading.value = false
  }
})

function cancel() {
  if (settings.value) sync(settings.value)
  error.value = ''
}

async function apply() {
  busy.value = true
  error.value = ''
  try {
    sync(await adminApi.setWriting(props.token, { detector: chosen.value }))
  } catch (e) {
    error.value = e instanceof AdminApiError ? e.message : t('Could not reach the server.')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div v-if="!loading && settings">
    <h1>{{ t('Writing tools') }}</h1>
    <p class="lead">{{ t('How the writing tools read the documents on this server.') }}</p>

    <fieldset v-if="settings.detectors.available.length" class="detectors">
      <legend>{{ t('Language detector') }}</legend>
      <p class="hint">
        {{ t('It tells the writing tools which language each word is in, so that an English word in a German text is not marked as a mistake. Apply takes effect for the next text the server reads.') }}
      </p>
      <label v-for="d in settings.detectors.available" :key="d.name" class="choice">
        <input v-model="chosen" type="radio" name="detector" :value="d.name" >
        <span class="name mono">{{ d.name }}</span>
        <span class="version">{{ t('version {version}', { version: d.version }) }}</span>
      </label>
      <p class="hint">
        {{ t('A detector of your own is a Python file in the detectors folder of the server’s state folder; the server reads it when it starts.') }}
      </p>
    </fieldset>
    <div v-else class="card">{{ t('This server has no language detectors.') }}</div>

    <template v-if="settings.detectors.left_out.length">
      <h2>{{ t('Detector files left out') }}</h2>
      <ul class="left-out">
        <li v-for="f in settings.detectors.left_out" :key="f.file"><span class="mono">{{ f.file }}</span>: {{ f.why }}</li>
      </ul>
    </template>

    <AdminPageFooter :changed="settings.changed.writing ?? null" :busy="busy" :error="error" @cancel="cancel" @apply="apply" />
  </div>
  <AdminPageState v-else :loading="loading" :error="error" />
</template>

<style scoped>
h1 {
  margin: 0 0 4px;
  font: 500 23px/1.3 var(--font-display);
}
h2 {
  margin: 20px 0 10px;
  font: 600 13px var(--font-ui);
  color: var(--muted);
}
.lead {
  margin: 0 0 22px;
  font-size: 13.5px;
  color: var(--muted);
}
.detectors {
  border: 0;
  margin: 0;
  padding: 0;
}
legend {
  padding: 0;
  margin-bottom: 6px;
  font: 600 13px var(--font-ui);
  color: var(--muted);
}
.choice {
  display: flex;
  align-items: baseline;
  gap: 10px;
  padding: 8px 12px;
  border: 1px solid var(--line-field);
  border-radius: 9px;
  background: var(--surface);
  margin-bottom: 6px;
  font-size: 13px;
  cursor: pointer;
}
.mono {
  font-family: var(--font-mono);
}
.version {
  color: var(--muted);
  font-size: 12px;
}
.hint {
  margin: 0 0 12px;
  font-size: 12px;
  color: var(--muted);
}
.card {
  border: 1px solid var(--line-field);
  border-radius: 12px;
  background: var(--surface);
  padding: 12px 18px;
  margin-bottom: 10px;
  font-size: 13px;
}
.left-out {
  margin: 0 0 16px;
  padding-left: 18px;
  font-size: 12.5px;
}
</style>
