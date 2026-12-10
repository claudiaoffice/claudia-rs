<script setup lang="ts">
// A built-in layout is not changed (E10.27, mock D): Edit this layout… on a slide that follows one, or choosing one in
// the strip, says so in words and offers New layout…, which makes a layout of one's own from it.
import { useI18n } from '~/lib/i18n'
import Modal from '~/components/ui/Modal.vue'

defineProps<{ name: string }>()
const emit = defineEmits<{ close: []; copy: [] }>()
const { t } = useI18n()
</script>

<template>
  <Modal :title="t('Edit this layout')" :width="460" @close="emit('close')">
    <div class="body" data-testid="built-in-layout">
      <p class="said">{{ t('“{name}” is built in and cannot be changed.', { name }) }}</p>
      <p class="note">{{ t('You can make a layout of your own from it and edit that. The slide stays on “{name}” until you choose the new layout for it.', { name }) }}</p>
      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="button" data-testid="built-in-new-layout" autofocus @click="emit('copy')">{{ t('New layout…') }}</button>
      </div>
    </div>
  </Modal>
</template>

<style scoped>
.body {
  display: grid;
  gap: 10px;
}
.said {
  margin: 0;
  font-weight: 600;
}
.note {
  margin: 0;
  color: var(--muted);
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
