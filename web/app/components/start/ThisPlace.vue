<script setup lang="ts">
// "This place" (mock 5 of E18.14, boards A and I): what this device is called, and the address to tell somebody who wants to
// send it a document.
import { computed, onBeforeUnmount, ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { useThisDevice } from '~/lib/this-device'

defineProps<{
  /** Whether its documents are shown. */
  shown: boolean
}>()
const emit = defineEmits<{ show: [] }>()
const { t } = useI18n()
const { told } = useThisDevice()
const device = computed(() => told.value?.device ?? null)

const row = ref<HTMLButtonElement | null>(null)
defineExpose({ focus: () => row.value?.focus() })
const renaming = ref(false)

const copied = ref(false)
let timer: ReturnType<typeof setTimeout> | undefined
async function copy(address: string) {
  await navigator.clipboard.writeText(address)
  copied.value = true
  clearTimeout(timer)
  timer = setTimeout(() => (copied.value = false), 3000)
}
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <section class="this-place" aria-labelledby="this-place" data-testid="this-place">
    <h2 id="this-place" class="servers-title">{{ t('This place') }}</h2>
    <template v-if="device">
      <div class="place" :class="{ reached: device.address, shown }">
        <button ref="row" class="server" type="button" :aria-current="shown ? 'true' : undefined" @click="emit('show')">
          <span class="dot" aria-hidden="true" />
          <span class="server-text">
            <span class="server-name" :title="device.name">{{ device.name }}</span>
            <span v-if="device.address" class="address" data-testid="own-address">{{ device.address }}</span>
            <span v-else class="state">{{ device.reach === 'no_network' ? t('no network') : t('not reachable') }}</span>
          </span>
        </button>
        <button v-if="device.address" class="btn small" type="button" :aria-label="t('Copy the address {address}', { address: device.address })" @click="copy(device.address)">{{ t('Copy') }}</button>
        <button class="server-action" type="button" :title="t('Rename this device…')" :aria-label="t('Rename this device…')" @click="renaming = true"><PencilIcon /></button>
      </div>
      <p v-if="device.address" class="hint">{{ t('Tell this address to someone who wants to send you a document.') }}</p>
      <p v-else-if="device.reach === 'no_network'" class="hint">{{ t('Other devices can’t reach this one right now. Its address appears here once it is connected to a network.') }}</p>
      <p v-else class="hint">{{ t('Other devices can’t reach this one: the settings file has “listen = false”.') }}</p>
    </template>
    <DeviceNameDialog v-if="renaming && device" :name="device.name" @close="renaming = false" />
    <p class="sr-only" role="status">{{ copied ? t('The address is copied.') : '' }}</p>
  </section>
</template>

<style scoped src="~/assets/start-sidebar.css"></style>
<style scoped>
.this-place {
  margin-bottom: 18px;
}
h2 {
  margin: 0;
}
.place {
  display: flex;
  align-items: center;
  gap: 1px;
  border-radius: 9px;
}
.place.shown {
  background: var(--app-soft);
}
.dot {
  width: 9px;
  height: 9px;
  flex: none;
  border-radius: 50%;
  border: 1.5px solid var(--line-field);
}
.reached .dot {
  border: 0;
  background: var(--teal);
}
.address,
.state {
  display: block;
  font-size: 12px;
  color: var(--muted);
}
.address {
  font-family: var(--font-mono);
  overflow-wrap: anywhere;
}
.hint {
  padding: 4px 9px 0 27px;
}
</style>
