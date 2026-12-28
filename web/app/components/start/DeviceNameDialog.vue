<script setup lang="ts">
// The pencil under "This place" (mock 5 of E18.14, board A): what this device is called, here and on every place it meets.
import { ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { useThisDevice } from '~/lib/this-device'
import Modal from '~/components/ui/Modal.vue'

const props = defineProps<{ name: string }>()
const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const { renameDevice } = useThisDevice()
const name = ref(props.name)
const problem = ref('')

async function save() {
  if (!name.value.trim()) return void (problem.value = t('A device needs a name.'))
  if (await renameDevice(name.value)) emit('close')
  else problem.value = t('This could not be saved. Close this window and try again.')
}
</script>

<template>
  <Modal :title="t('This device')" @close="emit('close')">
    <form class="form" novalidate data-testid="device-name-dialog" @submit.prevent="save">
      <label class="field">{{ t('Name') }}<input v-model="name" name="device-name" autocomplete="off" maxlength="200" autofocus :aria-invalid="problem ? 'true' : undefined" aria-describedby="device-name-hint device-name-problem" ></label>
      <p id="device-name-hint" class="hint">{{ t('Others see this name when you send them a document, and among their places.') }}</p>
      <div id="device-name-problem" role="alert"><p v-if="problem" class="error">{{ problem }}</p></div>
      <div class="buttons">
        <button class="btn primary" type="submit">{{ t('Save') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
      </div>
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
.hint {
  color: var(--muted);
  font-size: 12.5px;
}
.error {
  color: var(--rose);
  font-size: 13px;
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
