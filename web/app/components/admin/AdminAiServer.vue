<script setup lang="ts">
// The AI page's AI server (E3.15 S8, #894; mock e3-15-s8-documents-2-ai-server-states, agreed 2026-12-09): under
// "Answering now", whether the AI server of the local model is starting, ready, stopped or held down, read again every
// few seconds while the page is shown. Held down after three ends in five minutes (D1973), Start again starts it.
// Nothing shows where the local model does not run in an AI server (Claude, the stand-in, a server of one process).
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { adminApi, AdminApiError, type AiServerStatus } from '~/lib/admin-api'
import { aiServerChanged, aiServerWords } from '~/lib/admin-ai'
import { READ_EVERY_MS } from '~/lib/admin-documents'
import { clock } from '~/lib/people'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ token: string }>()
/** The AI server's state or its count of ends changed since the last read: the page reads its last error again. */
const emit = defineEmits<{ changed: [] }>()

const server = ref<AiServerStatus | null>(null)
const busy = ref(false)
const error = ref('')
const words = computed(() => (server.value ? aiServerWords(server.value, t) : null))

async function read() {
  try {
    take((await adminApi.aiServer(props.token)).server)
  } catch {
    // the page says for itself when the server cannot be reached
  }
}

function take(now: AiServerStatus | null) {
  const before = server.value
  server.value = now
  if (aiServerChanged(before, now)) emit('changed')
}

let timer: ReturnType<typeof setInterval> | undefined
function readWhileShown() {
  if (document.visibilityState === 'visible') void read()
}
onMounted(() => {
  void read()
  timer = setInterval(readWhileShown, READ_EVERY_MS)
  document.addEventListener('visibilitychange', readWhileShown)
})
onUnmounted(() => {
  clearInterval(timer)
  document.removeEventListener('visibilitychange', readWhileShown)
})

async function startAgain() {
  busy.value = true
  error.value = ''
  try {
    take((await adminApi.startAiServerAgain(props.token)).server)
  } catch (e) {
    error.value = e instanceof AdminApiError ? e.message : t('Could not reach the server.')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <!-- the status region is there before its words (UX-90): only what it shows changes -->
  <div role="status">
    <section v-if="server && words" class="ai-server" :class="words.tone" :aria-label="t('AI server')" data-testid="ai-server">
      <p class="head">{{ words.head }}</p>
      <p v-for="line in words.lines" :key="line" class="line">{{ line }}</p>
      <dl v-if="server.pid !== null">
        <dt>{{ t('AI server') }}</dt>
        <dd>
          {{ t('pid {pid} · since {time}', { pid: server.pid, time: server.since ? clock(server.since) : '' }) }}
          <template v-if="server.window"> · {{ t('window {n} tokens', { n: server.window }) }}</template>
        </dd>
      </dl>
      <div v-if="server.state === 'held'" class="again">
        <button class="btn primary" type="button" :disabled="busy" @click="startAgain">{{ t('Start again') }}</button>
        <span class="hint">{{ t('Saving this page starts it again too.') }}</span>
      </div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </section>
  </div>
</template>

<style scoped>
.ai-server {
  margin: 0 0 18px;
  padding: 12px 16px;
  border-radius: 10px;
  font-size: 12.5px;
}
.busy {
  background: var(--app-soft);
}
.good {
  background: color-mix(in srgb, var(--teal) 12%, var(--surface));
}
.quiet {
  background: var(--line);
}
.bad {
  background: color-mix(in srgb, var(--rose) 10%, var(--surface));
}
.head {
  margin: 0;
  font: 600 13px var(--font-ui);
}
.line {
  margin: 4px 0 0;
  color: var(--muted);
}
dl {
  display: flex;
  gap: 12px;
  margin: 10px 0 0;
}
dt {
  font-weight: 500;
}
dd {
  margin: 0;
  color: var(--muted);
}
.again {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 10px;
}
.hint {
  color: var(--muted);
}
.error {
  color: var(--bad-text);
  margin: 6px 0 0;
}
</style>
