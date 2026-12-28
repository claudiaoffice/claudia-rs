<script setup lang="ts">
// "Other places" (mock 5 of E18.14, boards A and F to H): the devices this one has met, whether each is online, Connect, and the
// pencil for its name and address (`PlaceDialog`). Choosing one shows the documents both have.
import { computed, nextTick, ref, watch } from 'vue'
import { useI18n } from '~/lib/i18n'
import { placeWords, useThisDevice, type Place } from '~/lib/this-device'

const props = defineProps<{
  /** The place whose documents are shown, by its id. */
  shown: string | null
}>()
const emit = defineEmits<{ show: [id: string]; removed: [] }>()
const { t } = useI18n()
const { told, connect } = useThisDevice()
const places = computed(() => told.value?.places ?? [])

/** The place whose window is open. */
const changing = ref<string | null>(null)
const changed = computed(() => places.value.find((place) => place.id === changing.value) ?? null)

const list = ref<HTMLUListElement | null>(null)
/** The place Connect was pressed for last, until the person is told how that went. */
const pressed = ref<string | null>(null)
/** What a screen reader is told of it. */
const said = ref('')

function press(place: Place) {
  if (place.state === 'connecting') return
  pressed.value = place.id
  said.value = '' // so that the same words are said again
  void connect(place.id)
}

/** Whoever had the focus on what is gone now goes on from the place `id`: from `what` in its row. */
async function keepFocusAt(id: string, what: '.server' | '.server-action') {
  await nextTick()
  if (document.activeElement === document.body) list.value?.querySelector<HTMLElement>(`li[data-place="${id}"] ${what}`)?.focus()
}
async function closed() {
  const id = changing.value
  changing.value = null
  if (id) await keepFocusAt(id, '.server-action')
}

// Said once Connect came to something, or another device answers. What a row offers goes with its state.
watch(places, (now, before) => {
  const focused = document.activeElement?.closest<HTMLElement>('[data-testid="other-places"] li')?.dataset.place
  if (focused) void keepFocusAt(focused, '.server')
  for (const place of now) {
    const was = before.find((each) => each.id === place.id)?.state
    if (place.state === was || place.state === 'connecting') continue
    if (place.id !== pressed.value && place.state !== 'other_device') continue
    said.value = t('{place}: {state}', { place: place.name, state: placeWords(place) })
    if (place.id === pressed.value) pressed.value = null
  }
})

/** The place of the open window is gone: removed there, or in another window. The page takes the focus only once the window over
 *  it is closed. */
async function removed() {
  changing.value = null
  await nextTick()
  emit('removed')
}
watch(changed, (place) => {
  if (!place && changing.value) void removed()
})
</script>

<template>
  <section v-if="places.length" class="other-places" aria-labelledby="other-places" data-testid="other-places">
    <h2 id="other-places" class="servers-title">{{ t('Other places') }}</h2>
    <ul ref="list">
      <li v-for="place in places" :key="place.id" :data-place="place.id" data-testid="place">
        <button class="server" type="button" :aria-current="props.shown === place.id ? 'true' : undefined" @click="emit('show', place.id)">
          <span class="dot" :class="place.state" aria-hidden="true" />
          <span class="server-text">
            <span class="server-name" :title="place.name">{{ place.name }}</span>
            <span class="state">{{ placeWords(place) }}</span>
          </span>
        </button>
        <button
          v-if="place.state !== 'online' && place.address"
          class="btn small"
          type="button"
          :aria-label="t('Connect to {place}', { place: place.name })"
          :aria-disabled="place.state === 'connecting'"
          @click="press(place)"
        ><span v-if="place.state === 'connecting'" class="spinner" aria-hidden="true" /><template v-else>{{ t('Connect') }}</template></button>
        <button class="server-action" type="button" :title="t('Name and address of {place}…', { place: place.name })" :aria-label="t('Name and address of {place}…', { place: place.name })" @click="changing = place.id">
          <PencilIcon />
        </button>
        <p v-if="place.other" class="error other">
          {{ t('“{device}” answers at {address}. No document is sent to it.', { device: place.other.name, address: place.other.address }) }}
          <button class="link" type="button" @click="changing = place.id">{{ t('Change the address…') }}</button>
        </p>
      </li>
    </ul>
    <PlaceDialog v-if="changed" :place="changed" @close="closed" @removed="removed" />
  </section>
  <p class="sr-only" role="status">{{ said }}</p>
</template>

<style scoped src="~/assets/start-sidebar.css"></style>
<style scoped>
.other-places {
  margin-bottom: 18px;
}
h2 {
  margin: 0;
}
li {
  flex-wrap: wrap;
}
.server {
  flex: 1 1 0;
}
.dot {
  width: 9px;
  height: 9px;
  flex: none;
  border-radius: 50%;
  border: 1.5px solid var(--line-field);
}
.dot.online {
  border: 0;
  background: var(--teal);
}
.dot.other_device {
  border: 0;
  background: var(--rose);
}
.state {
  display: block;
  font-size: 12px;
  color: var(--muted);
}
.other {
  flex: 1 0 100%;
  padding: 0 9px 8px 27px;
  font-size: 12px;
  overflow-wrap: anywhere;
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
.btn[aria-disabled='true'] {
  cursor: default;
}
.spinner {
  display: block;
  width: 14px;
  height: 14px;
  border: 2px solid var(--faint);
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
</style>
