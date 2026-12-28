<script setup lang="ts">
// File ▸ Manage ▸ Send Document… (mock 3 of E18.14): offers the document to another device, whose person accepts or declines.
// The offer outlives this window: the device goes on with it, and a notice says how it ended once this is closed.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from '~/lib/i18n'
import { isIpv6, nameOf, useThisDevice, type SendRefusal, type SendTo } from '~/lib/this-device'
import OneTimeCode from '~/components/dialogs/OneTimeCode.vue'
import Modal from '~/components/ui/Modal.vue'
import PlaceDialog from '~/components/start/PlaceDialog.vue'

const props = defineProps<{
  /** The document's id, what it is called, and its app. */
  document: string
  name: string
  app: 'computes' | 'composes' | 'creates'
  /** Whether the person is its only user so far. */
  onlyUser: boolean
  /** Whom the person has just invited, with their one-time code: it is shown only now, so it stays in sight here (mock 3, C). */
  invited?: { user: string; code: string }
}>()
const emit = defineEmits<{ close: [sent: boolean]; share: [] }>()
const { t } = useI18n()
const { told, inDialog, send, act } = useThisDevice()

/** Stands for a device by its address among the places. */
const ANOTHER = ''
const places = computed(() => told.value?.places ?? [])
const online = computed(() => places.value.filter((place) => place.state === 'online'))
/** For somebody just invited, rather a place that doesn't have the document yet. */
const without = props.invited && online.value.find((place) => !place.documents.includes(props.document))
/** The place chosen, by its id, or another device. */
const to = ref((without ?? online.value[0] ?? places.value[0])?.id ?? ANOTHER)
const address = ref('')
const refusal = ref<SendRefusal | null>(null)
const busy = ref(false)
/** An offer of the document that is still open: this window goes on with it, unless it is for somebody just invited, whose
 *  device is still to be chosen. */
const stillOpen = props.invited ? undefined : told.value?.sent.findLast((sent) => sent.document === props.document && ['connecting', 'waiting'].includes(sent.state))
/** The offer this window is about: one still open when it opens, else the one it makes. */
const offer = ref(stillOpen?.offer ?? '')
const shown = computed(() => told.value?.sent.find((sent) => sent.offer === offer.value) ?? null)
const state = computed(() => shown.value?.state ?? null)
const waits = computed(() => state.value === 'connecting' || state.value === 'waiting')
/** The form is shown until an offer is made, and again when nobody was reached. */
const asks = computed(() => !waits.value && state.value !== 'accepted' && state.value !== 'declined')
const byAddress = computed(() => to.value === ANOTHER)

const title = computed(() => nameOf({ name: props.name, app: props.app, size: 0 }))
const kind = computed(() => {
  const words = {
    composes: () => t('Text, with its whole history and chat'),
    computes: () => t('Table, with its whole history and chat'),
    creates: () => t('Slides, with their whole history and chat'),
  }
  return words[props.app]()
})

/** The place the document was sent to, if it was one, and the window that changes its address. */
const sentToId = ref<string | null>(null)
const sentTo = computed(() => places.value.find((place) => place.id === sentToId.value) ?? null)
const changing = ref(false)
// Removed, there or in another window: another has to be chosen. Not while the device is gone for a moment, and tells of none.
watch(places, (now) => {
  if (!told.value) return
  if (!sentTo.value) changing.value = false
  if (to.value !== ANOTHER && !now.some((place) => place.id === to.value)) to.value = now[0]?.id ?? ANOTHER
})

/** Why nothing was offered, or nobody answered: the sentence, and what to do about it. */
const problem = computed(() => {
  const where = shown.value?.to_address ?? address.value
  const notFound = refusal.value === 'no_address' || state.value === 'not_reached'
  if (notFound && isIpv6(where)) {
    return {
      title: t('No claudia can be reached at {address}.', { address: where }),
      more: t('This is an IPv6 address, and claudia uses IPv4 addresses, which look like 192.168.1.23. The other person finds theirs on the front page of their claudia, under This place.'),
    }
  }
  if (refusal.value === 'no_address') return { title: t('That is no address of a device.'), more: t('An address looks like 192.168.1.23.') }
  if (refusal.value) return { title: t('The document could not be sent.'), more: t('Close this window and try again.') }
  if (state.value === 'own_device') return { title: t('That is the address of this device.'), more: t('Ask the other person for the address on their front page.') }
  if (state.value === 'busy') return { title: t('{device} can’t be asked right now.', { device: shown.value?.to || where }), more: t('Too many questions wait for an answer there. Try again later.') }
  if (state.value === 'other_device') {
    const other = sentTo.value?.other
    return {
      title: t('This isn’t the “{place}” you know.', { place: shown.value?.to ?? '' }),
      more: other
        ? t('A different device, “{device}”, answers at {address}. The document was not sent. Ask the other person for the address of theirs.', { device: other.name, address: other.address })
        : t('A different device answers there. The document was not sent. Ask the other person for the address of theirs.'),
    }
  }
  if (state.value !== 'not_reached') return null
  return {
    title: where ? t('No claudia can be reached at {address}.', { address: where }) : t('{device} can’t be reached.', { device: shown.value?.to ?? '' }),
    more: t('Check the address, that claudia is running there, and that both devices are on the same network.'),
  }
})

// No notice says beside this window what it says itself.
watch(
  offer,
  (now, before) => {
    if (before) inDialog.delete(before)
    if (now) inDialog.add(now)
  },
  { immediate: true },
)
onBeforeUnmount(() => {
  inDialog.delete(offer.value)
  // How it ended was read here; one that waits is told by a notice later.
  if (shown.value && !waits.value) void act(offer.value, 'dismiss')
})

/** The first button beside what is said of an offer. It takes the focus when that takes the place of the form, or of what was
 *  said before, so that the keyboard is not left on something that is gone. */
const first = ref<HTMLButtonElement | null>(null)
watch(
  () => (asks.value ? null : state.value),
  (said) => {
    if (said) void nextTick(() => first.value?.focus())
  },
)

/** Forgets the offer before, and what was said of it. */
function startAnew() {
  if (shown.value) void act(offer.value, 'dismiss')
  offer.value = ''
  refusal.value = null
}

async function submit() {
  if (busy.value || (byAddress.value && !address.value.trim())) return
  await offerTo(byAddress.value ? { address: address.value } : { place: to.value })
}

async function offerTo(whom: SendTo) {
  startAnew()
  sentToId.value = 'place' in whom ? whom.place : null
  busy.value = true
  const made = await send(props.document, whom)
  busy.value = false
  if ('offer' in made) offer.value = made.offer
  else refusal.value = made.refused
}

/** Send again, to whom it was declined by. */
function again() {
  const before = shown.value
  if (!before) return
  const place = places.value.find((each) => each.address === before.to_address && each.name === before.to)
  void offerTo(place ? { place: place.id } : { address: before.to_address ?? '' })
}

/** The address may be another now: the form asks again. */
function closeChanging() {
  changing.value = false
  startAnew()
}

/** Closes this window: whether the document is on its way then. */
const close = () => emit('close', waits.value || state.value === 'accepted')

/** Takes the offer back. Who has a code to pass on stays here with it: the form asks again once the device says that the offer is
 *  gone, unless it was answered meanwhile. */
function takeBack() {
  void act(offer.value, 'take-back')
  if (!props.invited) emit('close', false)
}

const form = ref<HTMLFormElement | null>(null)
watch(asks, (again) => {
  if (again) void nextTick(() => form.value?.querySelector<HTMLInputElement>('input[autofocus]')?.focus())
})
</script>

<template>
  <!-- a click beside it would lose the code, which is shown only now -->
  <Modal :title="t('Send document')" :locked="!!invited" @close="close">
    <div class="document">
      <AppIcon :size="30" :app="app" />
      <p><span class="name">{{ title }}</span><span class="muted small">{{ kind }}</span></p>
    </div>
    <OneTimeCode v-if="invited" :code="invited.code" :user="invited.user" />

    <form v-if="asks" ref="form" class="form" data-testid="send-document" novalidate @submit.prevent="submit">
      <div v-if="onlyUser" class="box warn">
        <TransText tag="p" :text="t('Only you can open “{document}” so far. To let someone else open it, invite them first. {share}')">
          <template #document>{{ title }}</template>
          <template #share><button class="link" type="button" @click="emit('share')">{{ t('Share…') }}</button></template>
        </TransText>
      </div>
      <fieldset v-if="places.length" class="places">
        <legend>{{ t('To') }}</legend>
        <label v-for="place in places" :key="place.id" class="place" :class="{ on: to === place.id }">
          <input v-model="to" type="radio" name="to" :value="place.id" :autofocus="to === place.id" >
          <span class="words"><span class="name">{{ place.name }}</span><span v-if="place.address" class="muted small">{{ place.address }}</span></span>
          <span class="muted small online"><span class="dot" :class="{ on: place.state === 'online' }" aria-hidden="true" />{{ place.state === 'online' ? t('online') : t('not online') }}</span>
        </label>
        <label class="place" :class="{ on: byAddress }">
          <input v-model="to" type="radio" name="to" :value="ANOTHER" >
          <span class="words"><span class="name">{{ t('Another device') }}</span><span class="muted small">{{ t('by its address') }}</span></span>
        </label>
      </fieldset>
      <template v-if="byAddress">
        <label class="field">
          {{ t('Address') }}
          <input v-model="address" name="address" class="address" autocomplete="off" autocapitalize="off" spellcheck="false" autofocus :aria-invalid="problem ? 'true' : undefined" aria-describedby="send-hint send-problem" >
        </label>
        <p id="send-hint" class="muted small">{{ t('The other person finds it on the front page of their claudia, under This place.') }}</p>
      </template>
      <div id="send-problem" role="alert">
        <div v-if="problem" class="box bad" data-testid="send-problem"><p><strong>{{ problem.title }}</strong><br >{{ problem.more }}</p></div>
      </div>
      <div class="buttons">
        <button v-if="state === 'other_device' && sentTo && to === sentTo.id" class="btn primary" type="button" @click="changing = true">{{ t('Change the address…') }}</button>
        <button v-else class="btn primary" type="submit" :disabled="busy || (byAddress && !address.trim())">{{ problem ? t('Try again') : t('Send') }}</button>
        <button class="btn" type="button" @click="close">{{ invited ? t('Not now') : t('Cancel') }}</button>
      </div>
    </form>

    <div role="status" class="form">
      <template v-if="waits && shown">
        <p class="waiting" data-testid="send-waits">
          <span class="spinner" aria-hidden="true" />
          <TransText v-if="state === 'waiting'" :text="t('Waiting for {device} to accept…')"><template #device><b>{{ shown.to }}</b></template></TransText>
          <span v-else>{{ t('Looking for {address}…', { address: shown.to_address ?? shown.to }) }}</span>
        </p>
        <p class="muted">{{ t('You can close this window and go on writing. claudia tells you the answer.') }}</p>
      </template>
      <div v-else-if="state === 'accepted' && shown" class="box good" data-testid="send-accepted">
        <p>
          <strong>{{ t('{device} has accepted “{document}”.', { device: shown.to, document: title }) }}</strong><br >
          {{ t('It is now one of your places. When both of you are online, changes reach each other by themselves.') }}
        </p>
      </div>
      <div v-else-if="state === 'declined' && shown" class="box bad" data-testid="send-declined">
        <p><strong>{{ t('{device} has declined “{document}”.', { device: shown.to, document: title }) }}</strong><br >{{ t('Nothing was sent.') }}</p>
      </div>
    </div>
    <PlaceDialog v-if="changing && sentTo" :place="sentTo" @close="closeChanging" @removed="closeChanging" />
    <div v-if="!asks" class="buttons">
      <button ref="first" class="btn primary" type="button" @click="close">{{ state === 'accepted' ? t('Done') : t('Close') }}</button>
      <button v-if="waits" class="btn" type="button" @click="takeBack">{{ t('Don’t send') }}</button>
      <button v-if="state === 'declined'" class="btn" type="button" @click="again">{{ t('Send again') }}</button>
    </div>
  </Modal>
</template>

<style scoped>
.document {
  display: flex;
  align-items: center;
  gap: 12px;
}
.document p,
.words {
  min-width: 0;
  display: grid;
  gap: 2px;
}
.name {
  font-weight: 500;
  overflow-wrap: anywhere;
}
p {
  margin: 0;
}
.muted {
  color: var(--muted);
}
.small {
  font-size: 12.5px;
}
.form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
}
.form:empty {
  display: none;
}
.address {
  font-family: var(--font-mono);
}
.address[aria-invalid='true'] {
  border-color: var(--rose);
}
.box {
  padding: 10px 14px;
  border-radius: 9px;
  font-size: 13px;
  overflow-wrap: anywhere;
}
.box strong {
  font-weight: 600;
}
.box.warn {
  background: color-mix(in srgb, var(--apricot) 20%, var(--surface));
}
.box.good {
  background: color-mix(in srgb, var(--teal) 12%, var(--surface));
}
.box.bad {
  background: color-mix(in srgb, var(--rose) 11%, var(--surface));
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--app-text);
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}
.places {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  border: 0;
}
.places legend {
  margin-bottom: 6px;
  padding: 0;
  font-size: 12.5px;
  color: var(--muted);
}
.place {
  display: flex;
  align-items: center;
  gap: 11px;
  padding: 9px 12px;
  border: 1px solid var(--line-field);
  border-radius: 10px;
  cursor: pointer;
}
.place.on {
  border-color: var(--text);
  box-shadow: inset 0 0 0 1px var(--text);
}
.words {
  flex: 1;
}
.online {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
}
.dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  border: 1.5px solid var(--line-field);
}
.dot.on {
  border: 0;
  background: var(--teal);
}
.waiting {
  display: flex;
  align-items: center;
  gap: 10px;
}
.spinner {
  flex: none;
  width: 17px;
  height: 17px;
  border: 2.5px solid var(--faint);
  border-top-color: var(--iris);
  border-radius: 50%;
  animation: turn 1s linear infinite;
}
@keyframes turn {
  to {
    transform: rotate(360deg);
  }
}
@media (prefers-reduced-motion: reduce) {
  .spinner {
    animation: none;
  }
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
