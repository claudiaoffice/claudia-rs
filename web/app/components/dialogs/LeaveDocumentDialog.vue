<script setup lang="ts">
// File ▸ Manage ▸ My Role… ▸ Leave the Document… (D141, UX-98). Confirms it is really you, with your own current
// password, before removing you — not the password that opened this connection a moment ago, in case somebody is
// still at your desk. An owner or editor is told that her private notes go with her, and may export them first
// (D1112, D2123); the box is the same whether or not she has any. A viewer has none (D1118), so hers says nothing.
import { computed, ref } from 'vue'
import type { DocumentWindowSession } from '~/lib/window-session'
import { downloadBase64 } from '~/lib/download'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ session: DocumentWindowSession }>()
const emit = defineEmits<{ close: []; left: [] }>()

const password = ref('')
const busy = ref(false)
const hasNotes = computed(() => props.session.state.me.role !== 'viewer')

async function leave() {
  busy.value = true
  if (await props.session.account.leave(password.value)) emit('left')
  busy.value = false
}

async function exportNotes() {
  busy.value = true
  const file = await props.session.exportPrivateNotes()
  if (file !== false) await downloadBase64(file.filename, file.content_type, file.data)
  busy.value = false
}
</script>

<template>
  <Modal :title="t('Leave this document')" @close="emit('close')">
    <TransText tag="p" class="lead" :text="t('You will no longer be able to open {doc}, unless somebody adds you again. Confirm it is you with your own current password.')">
      <template #doc><b>{{ session.state.doc }}</b></template>
    </TransText>
    <div v-if="hasNotes" class="notes" data-testid="private-notes-go">
      <p>{{ t('Your private notes in “{doc}” are deleted when you leave. Nobody can get them back afterwards.', { doc: session.state.doc }) }}</p>
      <button class="btn" type="button" :disabled="busy" @click="exportNotes">{{ t('Export my private notes…') }}</button>
    </div>
    <form class="form" @submit.prevent="leave">
      <label class="field">{{ t('Your password') }}<PasswordInput v-model="password" autocomplete="current-password" /></label>
      <div class="buttons">
        <button class="btn primary" type="submit" :disabled="busy || !password">{{ t('Leave document') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.lead {
  margin: 0;
  color: var(--muted);
}
.notes {
  display: grid;
  gap: 8px;
  justify-items: start;
  padding: 10px 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
}
.notes p {
  margin: 0;
}
.form {
  display: grid;
  gap: 12px;
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
