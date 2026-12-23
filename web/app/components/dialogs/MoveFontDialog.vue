<script setup lang="ts">
// Add to server… on the line of a kept font (E3.13 slice k; `fonts-9-add-font.svg` C; D1058): the server takes the font
// for its own people (*This server*), with a licence in words that says where it came from, and the document stops
// keeping it. The administrator's sign-in is asked when this tab has none; the server refuses everyone else (D151).
import { onMounted, ref } from 'vue'
import AdminSignIn from '~/components/admin/AdminSignIn.vue'
import { canSignInHere, licenceNote } from '~/lib/add-font'
import { useAdminSession } from '~/lib/admin-session'
import type { DocumentWindowSession } from '~/lib/window-session'
import type { FontRow } from '~/lib/fonts-in-document'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: DocumentWindowSession; row: FontRow; server: string }>()
const emit = defineEmits<{ close: [] }>()

const admin = useAdminSession()
const licence = ref(licenceNote(props.row.came_with, props.session.state.doc))
const busy = ref(false)
const error = ref('')
const signIn = ref<InstanceType<typeof AdminSignIn> | null>(null)
const serverReachable = canSignInHere(props.session.state.host, location.host)

onMounted(() => void admin.refresh())

async function move() {
  if (busy.value || !licence.value.trim()) return
  busy.value = true
  error.value = ''
  try {
    const token = await signIn.value?.token()
    if (!token) return
    const refused = await props.session.addFontToServer({ family: props.row.family, admin: token, licence: licence.value.trim() })
    if (!refused) emit('close')
    else if (refused.code === 'unauthorized') await signIn.value?.ended(t('{server} did not take this sign-in; sign in again. Nothing was added.', { server: props.server }))
    else error.value = refused.message
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Modal :title="t('Add {font} to {server}?', { font: row.family, server })" :width="640" @close="emit('close')">
    <form class="form" @submit.prevent="move">
      <p>{{ t('Everyone using {server} will find it under Server settings ▸ Fonts. Only this server’s people receive it; its file never leaves with a download or an export, and a PDF carries only the letters it uses. This document stops keeping it.', { server }) }}</p>
      <label class="field">
        {{ t('Licence, in words (the administrator can change it later)') }}
        <input v-model="licence" autocomplete="off" required data-testid="move-font-licence" >
      </label>
      <p v-if="!serverReachable" class="why" role="alert">{{ t('This page cannot sign in to {server}: open its settings from its own address.', { server }) }}</p>
      <AdminSignIn v-else ref="signIn" :admin="admin" :server="server" />
      <p v-if="error" class="why" role="alert">{{ error }}</p>
      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" :disabled="busy || !serverReachable || !licence.trim()" data-testid="move-font-confirm">{{ t('Add to server') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  gap: 12px;
}
.form p {
  margin: 0;
}
.field {
  display: grid;
  gap: 4px;
  font-size: 11px;
  font-weight: 500;
  color: var(--muted);
}
.field input {
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--line-field);
  border-radius: 7px;
}
.why {
  color: color-mix(in srgb, var(--rose) 72%, var(--text));
  font-size: 12px;
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
