<script setup lang="ts">
// The notices about documents between devices (mock 4 of E18.14): what somebody wants to send, what became of it, and the
// answer to what this person sent. The same in every window of the device; an answer in one clears it in all. They take no
// focus.
import { computed } from 'vue'
import { useI18n } from '~/lib/i18n'
import { fileWords, nameOf, receivedToTell, sentToTell, useThisDevice } from '~/lib/this-device'

defineProps<{
  /** On the front page they stand on top of the list, in a document's window in its corner. */
  onFrontPage?: boolean
}>()
const emit = defineEmits<{ open: [document: string, app: string] }>()
const { t } = useI18n()
const { told, inDialog, act } = useThisDevice()

const received = computed(() => receivedToTell(told.value))
const sent = computed(() => sentToTell(told.value, inDialog))
const ownName = computed(() => told.value?.device.name ?? '')

function open(offer: string, document: string, app: string | null) {
  void act(offer, 'dismiss')
  emit('open', document, app ?? 'composes')
}
</script>

<template>
  <!-- always there, so that a screen reader is told what comes into it -->
  <div class="offers" :class="{ corner: !onFrontPage }" role="status" data-testid="offers">
    <section v-for="o in received" :key="o.offer" class="notice" :class="o.state" :aria-label="nameOf(o.file)" data-testid="offer">
      <div class="head">
        <AppIcon :size="28" :app="o.file.app ?? 'claudia'" />
        <TransText v-if="o.state === 'asked'" tag="p" :text="t('{device} wants to send you {document}')">
          <template #device><b>{{ o.from }}</b></template>
          <template #document><b>{{ nameOf(o.file) }}</b></template>
        </TransText>
        <TransText v-else-if="o.state === 'arrived'" tag="p" :text="t('{document} is on {device} now.')">
          <template #document><b>{{ nameOf(o.file) }}</b></template>
          <template #device>{{ ownName }}</template>
        </TransText>
        <TransText v-else-if="o.state === 'withdrawn'" tag="p" :text="t('{device} is no longer sending {document}.')">
          <template #device>{{ o.from }}</template>
          <template #document><b>{{ nameOf(o.file) }}</b></template>
        </TransText>
        <TransText v-else tag="p" :text="t('{document} could not be kept on {device}. Is there room on the disk?')">
          <template #document><b>{{ nameOf(o.file) }}</b></template>
          <template #device>{{ ownName }}</template>
        </TransText>
      </div>
      <template v-if="o.state === 'asked'">
        <p class="small muted">{{ fileWords(o) }}</p>
        <p v-if="!o.from_a_place" class="small">
          {{ t('You don’t know this device yet. If you accept, it becomes one of your places, and {device} one of its places.', { device: ownName }) }}
        </p>
        <div class="buttons">
          <button class="btn primary" type="button" @click="act(o.offer, 'accept')">{{ t('Accept') }}</button>
          <button class="btn" type="button" @click="act(o.offer, 'decline')">{{ t('Decline') }}</button>
        </div>
      </template>
      <template v-else-if="o.state === 'arrived' && o.document">
        <p class="small muted">{{ t('In your working folder, from {device}. To open it the first time you need the code its owner tells you.', { device: o.from }) }}</p>
        <div class="buttons">
          <button class="btn primary" type="button" @click="open(o.offer, o.document, o.file.app)">{{ t('Open…') }}</button>
          <button class="btn" type="button" @click="act(o.offer, 'dismiss')">{{ t('Later') }}</button>
        </div>
      </template>
      <div v-else class="buttons">
        <button class="btn" type="button" @click="act(o.offer, 'dismiss')">{{ t('Close') }}</button>
      </div>
    </section>
    <section v-for="o in sent" :key="o.offer" class="notice" :class="o.state" :aria-label="nameOf(o.file)" data-testid="answer">
      <div class="head">
        <AppIcon :size="28" :app="o.file.app ?? 'claudia'" />
        <p v-if="o.state === 'accepted'">{{ t('{device} has accepted “{document}”.', { device: o.to, document: nameOf(o.file) }) }}</p>
        <p v-else-if="o.state === 'declined'">{{ t('{device} has declined “{document}”.', { device: o.to, document: nameOf(o.file) }) }}</p>
        <p v-else-if="o.state === 'busy'">{{ t('{device} can’t be asked right now. “{document}” was not sent.', { device: o.to || (o.to_address ?? ''), document: nameOf(o.file) }) }}</p>
        <p v-else-if="o.state === 'other_device'">{{ t('A different device than {device} answers at {address}. “{document}” was not sent.', { device: o.to, address: o.to_address ?? '', document: nameOf(o.file) }) }}</p>
        <p v-else>{{ t('No claudia can be reached at {address}. “{document}” was not sent.', { address: o.to_address ?? o.to, document: nameOf(o.file) }) }}</p>
      </div>
      <div class="buttons">
        <button class="btn" type="button" @click="act(o.offer, 'dismiss')">{{ t('Close') }}</button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.offers {
  display: grid;
  gap: 12px;
}
.offers.corner {
  position: fixed;
  right: 16px;
  bottom: 100px; /* above the status bar and the field of the chat, where somebody may be typing */
  z-index: 40;
  width: min(360px, calc(100vw - 32px));
  max-height: calc(100vh - 220px);
  overflow: auto;
}
/* The room around nothing must not take a click meant for the document. */
.offers.corner:empty {
  display: none;
}
.offers:not(.corner):not(:empty) {
  margin-bottom: 24px;
}
.notice {
  display: grid;
  gap: 10px;
  padding: 16px 18px;
  background: var(--surface);
  color: var(--text);
  border: 1px solid var(--line-field);
  border-radius: 12px;
  box-shadow: var(--shadow);
}
.offers:not(.corner) .notice.asked {
  border-color: var(--iris);
}
.head {
  display: flex;
  align-items: center;
  gap: 11px;
}
.head p {
  min-width: 0;
  overflow-wrap: anywhere;
}
p {
  margin: 0;
}
b {
  font-weight: 600;
}
.small {
  font-size: 12.5px;
}
.muted {
  color: var(--muted);
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
