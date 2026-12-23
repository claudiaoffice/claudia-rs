<script setup lang="ts">
// A composes window on a `claudia` device, on protocol 4 (Taiga #1048): how it stands with its device and the device
// with the others, the notes, the text (#1055), and who is here with their locks. The drawing of carets, locks and
// previews (#1056) comes into it later. No mock exists for the bar or the notes yet (design/README.md): they take
// the plainest existing styles, the document frame's banner and the people's colour dots, until the owner decides.
import { computed, nextTick, ref, watch } from 'vue'
import type { DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'
import { showsNotConnected } from '~/lib/protocol-4/other-devices'
import { locksOf } from '~/lib/protocol-4/people'
import { alsoWroteNote, indicatorWords, lockWords, lostDeviceBar, myName, notConnectedBar, personName } from '~/lib/protocol-4/window-words'
import { labelOf } from '~/lib/document-choice'
import { useI18n } from '~/lib/i18n'
import DeviceTextView from './DeviceTextView.vue'

const { t } = useI18n()
const props = defineProps<{ session: DeviceComposesSession }>()
const emit = defineEmits<{ leave: [] }>()
const state = props.session.state

const bar = computed(() => {
  if (state.status === 'reconnecting') return lostDeviceBar()
  if (state.status === 'open' && showsNotConnected(state)) return notConnectedBar()
  return ''
})
const locks = computed(() => locksOf(state))
const indicator = computed(() => indicatorWords(state.status, state))
const goneAction = ref<HTMLButtonElement | null>(null)
// The overlay of a closed window takes the focus, as the document frame's does, so that the keyboard is on its button.
watch(
  () => state.status,
  (status) => {
    if (status === 'closed') void nextTick(() => goneAction.value?.focus())
  },
)
const indicatorTone = computed(() => (state.status === 'open' && !state.apart ? 'open' : state.status === 'closed' ? 'closed' : 'reconnecting'))

</script>

<template>
  <main class="device-window" data-testid="device-composes-window" :data-document="state.doc">
    <header>
      <h1>{{ labelOf({ id: state.doc, name: state.name }) }}</h1>
      <p class="indicator" role="status" data-testid="device-link-indicator">
        <span class="dot" :class="indicatorTone" aria-hidden="true" />
        {{ indicator }}
      </p>
    </header>
    <div v-if="bar" class="banner" role="alert" data-testid="device-bar">{{ bar }}</div>
    <ul class="notes" :class="{ empty: !state.alsoWrote.length }" role="status">
      <li v-for="note in state.alsoWrote" :key="note.branch" data-testid="also-wrote">{{ alsoWroteNote(note) }}</li>
    </ul>
    <DeviceTextView :session="session" />
    <section class="people" :aria-label="t('Who is here')">
      <h2>{{ t('Who is here') }}</h2>
      <ul>
        <li v-if="state.me">
          <span class="swatch" :style="{ background: state.me.color }" aria-hidden="true" />{{ myName(state.me.user) }}
        </li>
        <li v-for="person in state.people" :key="person.id" data-testid="person">
          <span class="swatch" :style="{ background: person.color }" aria-hidden="true" />{{ personName(person.user) }}
        </li>
      </ul>
      <ul v-if="locks.length">
        <li v-for="(lock, k) in locks" :key="k" data-testid="lock">{{ lockWords(lock) }}</li>
      </ul>
    </section>
    <div v-if="state.status === 'closed'" class="gone" role="alertdialog" aria-modal="true" aria-labelledby="device-gone-title" aria-describedby="device-gone-said">
      <div>
        <h2 id="device-gone-title">{{ t('This window is closed') }}</h2>
        <p id="device-gone-said">{{ state.error }}</p>
        <button ref="goneAction" class="btn primary" type="button" @click="emit('leave')">{{ t('Back to the start') }}</button>
      </div>
    </div>
  </main>
</template>

<style scoped src="../../assets/document-overlays.css"></style>
<style scoped>
.device-window {
  position: relative;
  min-height: 100vh;
  background: var(--page);
  color: var(--text);
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 8px 16px;
  border-bottom: 1px solid var(--line);
}
h1 {
  font: 400 18px var(--font-display);
  margin: 0;
}
.indicator {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  font-size: 13px;
}
.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--muted);
}
.dot.open {
  background: var(--teal);
}
.dot.reconnecting {
  background: var(--apricot);
}
.notes {
  margin: 0;
  padding: 6px 16px;
  list-style: none;
  border-bottom: 1px solid var(--line);
}
.notes.empty {
  padding: 0;
  border: none;
}
.people {
  padding: 8px 16px;
}
.people h2 {
  font-size: 13px;
  color: var(--muted);
  margin: 0 0 4px;
}
.people ul {
  margin: 0 0 8px;
  padding: 0;
  list-style: none;
}
.swatch {
  display: inline-block;
  width: 9px;
  height: 9px;
  border-radius: 50%;
  margin-right: 6px;
}
</style>
