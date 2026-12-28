<script setup lang="ts">
// A place's name on this device and its address, and removing it (mock 5 of E18.14, boards C to E). The device looks who answers at
// a new address before it keeps it, so that a mistyped one swaps no device for another.
import { onBeforeUnmount, ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { useThisDevice, type Place } from '~/lib/this-device'
import Modal from '~/components/ui/Modal.vue'

const props = defineProps<{ place: Place }>()
const emit = defineEmits<{ close: []; removed: [] }>()
const { t } = useI18n()
const { changePlace, removePlace } = useThisDevice()

// As they were when the window opened: a new name shows in the list while the address is still looked for.
const title = props.place.name
const before = props.place.address ?? ''
const name = ref(title)
const address = ref(before)
const busy = ref(false)
/** Why the address was not changed. */
const problem = ref('')
/** Whether the person is asked if the place is to go. */
const removing = ref(false)
const removes = ref(false)
/** Ends the looking for who answers at the new address: Cancel, or removing, changes nothing. */
let saving = new AbortController()
onBeforeUnmount(() => saving.abort())

async function save() {
  if (busy.value) return
  saving = new AbortController()
  const { signal } = saving
  const typed = address.value.trim()
  busy.value = true
  problem.value = ''
  const done = await changePlace(props.place.id, { name: name.value === title ? null : name.value, address: typed === before ? null : typed }, signal)
  busy.value = false
  if (signal.aborted) return
  if (!('refused' in done)) return emit('close')
  problem.value = {
    other_device: () => t('A different device, “{device}”, answers at {address}. The address wasn’t changed.', { device: done.device ?? '', address: typed }),
    own_device: () => t('That is the address of this device. The address wasn’t changed.'),
    no_address: () => t('That is no address of a device. An address looks like 192.168.1.23.'),
    no_place: () => t('This place was removed in another window.'),
    unreachable: () => t('This could not be saved. Close this window and try again.'),
  }[done.refused]()
}

/** What was wrong with the address is no longer the matter. */
function askToRemove() {
  saving.abort()
  problem.value = ''
  removing.value = true
}

async function remove() {
  if (removes.value) return
  removes.value = true
  const done = await removePlace(props.place.id)
  removes.value = false
  if (done) emit('removed')
  else problem.value = t('The place could not be removed. Close this window and try again.')
}
</script>

<template>
  <Modal v-if="removing" key="remove" :title="t('Remove {place}?', { place: title })" @close="emit('close')">
    <p>{{ t('It goes from your places, and this device no longer connects to it.') }}</p>
    <p>{{ t('The documents you both have stay on both devices, but changes no longer pass directly between the two. The other person can still open their copies.') }}</p>
    <p class="muted">{{ t('It becomes a place again when one of you sends the other a document and it is accepted.') }}</p>
    <p v-if="problem" class="error" role="alert">{{ problem }}</p>
    <div class="buttons">
      <button class="btn" type="button" autofocus @click="emit('close')">{{ t('Cancel') }}</button>
      <button class="btn primary" type="button" @click="remove">{{ t('Remove') }}</button>
    </div>
  </Modal>
  <Modal v-else key="change" :title="title" @close="emit('close')">
    <form class="form" novalidate data-testid="place-dialog" @submit.prevent="save">
      <label class="field">{{ t('Name') }}<input v-model="name" name="place-name" autocomplete="off" maxlength="200" autofocus aria-describedby="place-name-hint" ></label>
      <p id="place-name-hint" class="hint">{{ t('Only you see this name. Without one, the place is called as it calls itself.') }}</p>
      <label class="field">
        {{ t('Address') }}
        <input v-model="address" name="place-address" class="address" autocomplete="off" autocapitalize="off" spellcheck="false" :aria-invalid="problem ? 'true' : undefined" aria-describedby="place-address-hint place-problem" >
      </label>
      <p id="place-address-hint" class="hint">{{ t('If the address has changed, ask the other person: it is on the front page of their claudia, under This place.') }}</p>
      <div id="place-problem" role="alert"><p v-if="problem" class="error">{{ problem }}</p></div>
      <div class="buttons">
        <button class="btn primary" type="submit">{{ t('Save') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <span role="status" class="hint">{{ busy ? t('Looking who answers there…') : '' }}</span>
      </div>
      <div class="apart"><button class="btn" type="button" @click="askToRemove">{{ t('Remove this place…') }}</button></div>
    </form>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
}
p {
  margin: 0;
}
.hint,
.muted {
  color: var(--muted);
}
.hint {
  font-size: 12.5px;
}
.address {
  font-family: var(--font-mono);
}
.address[aria-invalid='true'] {
  border-color: var(--rose);
}
.error {
  color: var(--rose);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.buttons {
  display: flex;
  align-items: center;
  gap: 10px;
}
.apart {
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
</style>
