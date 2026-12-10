<script setup lang="ts">
// Preferences ▸ Signing… (E2.14 #914, D2208): sign my changes with my own PGP key, kept by the desktop app on this
// computer. The dialog asks the desktop app and shows what it answers; the key file and the passphrase are only ever in
// the desktop app's own windows (D2209), so this dialog has no field for either. Logic: lib/signing.ts.
import { onMounted, ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { currentLocale } from '~/lib/locale'
import { currentShell } from '~/lib/shell-bridge'
import { SigningControl, signingView, type SigningView } from '~/lib/signing'

const { t } = useI18n()
const emit = defineEmits<{ close: []; signed: [] }>()

const shell = currentShell()
const control = shell ? new SigningControl(shell, currentLocale()) : null
const view = ref<SigningView>(signingView(false, null, currentLocale()))
const busy = ref(false)
const name = ref('')
const email = ref('')
const creating = ref(false)

/** Run one step of the dialog. `changes`: it may turn signing on, and then the open document gets the public key now,
 * not only the next time it opens (D2207); asking how things stand when the dialog opens changes nothing. */
async function step(run: () => Promise<SigningView> | SigningView, changes = true) {
  busy.value = true
  const wasOn = view.value.on
  view.value = await run()
  busy.value = false
  if (changes && !wasOn && view.value.on) emit('signed')
}

onMounted(() => {
  if (control) void step(() => control.start(), false)
})

function toggle(event: Event) {
  const on = (event.target as HTMLInputElement).checked
  if (control) void step(() => control.turn(on))
}

const emailLooksRight = () => /^[^@\s]+@[^@\s]+$/.test(email.value.trim())
</script>

<template>
  <Modal :title="t('Signing')" :width="520" @close="emit('close')">
    <div class="form">
      <div class="card">
        <label class="row">
          <span class="text">
            <span class="title">{{ t('Sign my changes with a PGP key') }}</span>
            <span class="lead">{{ t('Adds a verifiable signature to entries you create. Off by default — most people don’t need this.') }}</span>
          </span>
          <input
            type="checkbox"
            role="switch"
            data-testid="signing-switch"
            :checked="view.on"
            :disabled="view.mode === 'browser' || busy"
            @change="toggle"
          >
        </label>

        <div v-if="view.mode === 'on' && view.key" class="row key" data-testid="signing-key">
          <span class="text">
            <span class="title">{{ t('Signing key') }}</span>
            <span class="lead mono" :title="view.key.fingerprint">{{ view.key.short }} · {{ t('created {date}', { date: view.key.created }) }}</span>
            <span v-if="view.key.owner" class="lead">{{ view.key.owner }}</span>
          </span>
          <button class="btn" type="button" :disabled="busy" @click="view = control!.change()">{{ t('Change…') }}</button>
        </div>
      </div>

      <p v-if="view.mode === 'browser'" class="lead" data-testid="signing-browser">
        {{ t('Your signing key is kept by the Claudia desktop app on your computer. Open this document there to sign; a browser signs through the desktop app.') }}
      </p>
      <p v-else-if="view.mode === 'on'" class="lead">{{ t('This device can sign your changes in any document you open.') }}</p>

      <div v-if="view.mode === 'choose'" class="choose" data-testid="signing-choose">
        <template v-if="!creating">
          <button class="btn primary" type="button" :disabled="busy" @click="step(() => control!.importKey())">{{ t('Import a key…') }}</button>
          <button class="btn" type="button" :disabled="busy" @click="creating = true">{{ t('Create a key') }}</button>
          <button class="btn" type="button" :disabled="busy" @click="view = control!.back()">{{ t('Cancel') }}</button>
          <p class="lead">{{ t('The desktop app asks for the key file and its passphrase in a window of its own.') }}</p>
        </template>
        <form v-else class="create" @submit.prevent="step(() => control!.createKey(name, email))">
          <label>{{ t('Name') }} <input v-model="name" type="text" maxlength="128" required></label>
          <label>{{ t('Email') }} <input v-model="email" type="email" maxlength="254" required></label>
          <p class="lead">{{ t('They go into the public key, which others see. The desktop app then asks for a passphrase.') }}</p>
          <div class="buttons">
            <button class="btn primary" type="submit" :disabled="busy || !name.trim() || !emailLooksRight()">{{ t('Create Key') }}</button>
            <button class="btn" type="button" :disabled="busy" @click="creating = false">{{ t('Back') }}</button>
          </div>
        </form>
      </div>

      <p v-if="view.problem" class="problem" role="alert" data-testid="signing-problem">{{ view.problem }}</p>

      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Close') }}</button>
      </div>
    </div>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  gap: 12px;
}
.card {
  border: 1px solid var(--line);
  border-radius: 12px;
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 12px 16px;
}
.row.key {
  border-top: 1px solid var(--line);
}
.text {
  display: grid;
  gap: 2px;
}
.title {
  font-weight: 500;
}
.lead {
  margin: 0;
  color: var(--muted);
}
.mono {
  font-family: var(--font-mono);
}
.choose,
.create {
  display: grid;
  gap: 8px;
}
.create label {
  display: grid;
  gap: 4px;
}
.buttons {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
}
.problem {
  margin: 0;
  color: var(--bad-text);
}
</style>
