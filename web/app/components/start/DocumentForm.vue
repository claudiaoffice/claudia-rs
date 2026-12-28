<script setup lang="ts">
// The form of the front page that opens a document or creates one: its name, the person's name and password, the way back in
// with the recovery key, the collections the document is in, and "Or start a new one". What it does is
// `useDocumentForm`'s; this shows it.
import { computed, nextTick, ref, type Reactive } from 'vue'
import type { Collections } from '~/lib/collections'
import type { DocumentForm } from '~/lib/document-form'
import { useI18n } from '~/lib/i18n'
import { keyOf } from '~/lib/mine'

const props = defineProps<{
  /** What was typed and what the buttons do: the same object for as long as the form is shown. */
  documentForm: Reactive<DocumentForm>
  collections: Reactive<Collections>
  origin: string
  /** The apps the server hosts. */
  apps: string[]
  /** Whether a new document may be of any of them: then it is asked which. */
  showsAll: boolean
}>()
const { t } = useI18n()
const form = props.documentForm

const documentField = ref<HTMLInputElement | null>(null)
const nameField = ref<HTMLInputElement | null>(null)
/** The first control of "Or start a new one", for File ▸ New in the native menu. */
const createButton = ref<HTMLButtonElement | null>(null)
const chosenKey = computed(() => keyOf({ origin: props.origin, app: form.docApp, id: form.meantId }))
const APP_WORDS: Record<string, () => string> = { computes: () => t('Table'), composes: () => t('Text'), creates: () => t('Slides') }

function focusDocument() {
  documentField.value?.focus()
}
function showStartNew() {
  createButton.value?.scrollIntoView({ block: 'nearest' })
  focusDocument()
}
/** The first field still to fill in with a code, or the link that leads there: the focus stays where the person is. */
const codeField = ref<HTMLInputElement | null>(null)
const codeLink = ref<HTMLButtonElement | null>(null)
async function useCode(on: boolean) {
  form.withCode = on
  form.error = form.codeError = form.password = ''
  await nextTick()
  if (on) (!form.doc ? documentField.value : !form.user ? nameField.value : codeField.value)?.focus()
  else codeLink.value?.focus()
}
/** The document `id`, already in the form, has just come from another device: its code is asked for. */
function openArrived(id: string) {
  form.hasArrived(id)
  return useCode(true)
}
defineExpose({ focusDocument, showStartNew, openArrived })
</script>

<template>
  <form class="document-form" @submit.prevent="form.go(form.recovering ? 'recover' : 'open')">
    <!-- what the recovery key cannot give back, said before anything is done (D1111, D2123) -->
    <p v-if="form.recovering" class="hint" data-testid="recovery-loses-notes">
      {{ t('The recovery key gives you a new password and keeps your role. It cannot open your private notes: your scrapbook in this document starts empty again.') }}
    </p>
    <p v-if="form.withCode" class="hint">{{ t('For the first time you open a document you were invited to. From then on you use your password.') }}</p>
    <label class="field">{{ t('Document') }}<input ref="documentField" v-model="form.doc" name="document" autocomplete="off" :placeholder="t('budget-2027')" ></label>
    <label class="field">{{ t('Your name') }}<input ref="nameField" v-model="form.user" name="user" autocomplete="username" :placeholder="t('ann')" ></label>
    <label v-if="form.recovering" class="field">
      {{ t('Recovery key') }}<input v-model="form.recoveryKey" name="recovery-key" autocomplete="off" spellcheck="false" :placeholder="t('ABCD-EFGH-…')" >
    </label>
    <template v-if="form.withCode">
      <label class="field">
        {{ t('One-time code') }}<input
          ref="codeField"
          v-model="form.code"
          class="code"
          name="one-time-code"
          autocomplete="off"
          autocapitalize="characters"
          spellcheck="false"
          :aria-invalid="form.codeError ? 'true' : undefined"
          :aria-describedby="form.codeError ? 'code-error' : undefined"
        >
      </label>
      <p v-if="form.codeError" id="code-error" class="error" role="alert">{{ form.codeError }}</p>
    </template>
    <label class="field">
      {{ form.recovering ? t('New password') : form.withCode ? t('Choose a password') : t('Password') }}
      <PasswordInput v-model="form.password" name="password" :autocomplete="form.recovering || form.withCode ? 'new-password' : 'current-password'" />
    </label>
    <p v-if="form.withCode" class="hint">{{ t('At least 8 characters, with a capital letter, a small letter and a digit. It opens this document only.') }}</p>
    <p v-if="form.error" class="error" role="alert">{{ form.error }}</p>
    <div role="status">
      <p v-if="form.wait.said" class="error wait" data-testid="login-wait">
        {{ form.wait.said }} <span v-if="form.wait.waiting" aria-hidden="true">({{ form.wait.left }} s)</span>
      </p>
    </div>
    <div class="buttons">
      <template v-if="form.recovering">
        <button class="btn primary" type="submit" :disabled="form.busy || form.wait.waiting">{{ t('Get back in') }}</button>
        <button class="btn" type="button" :disabled="form.busy" @click="form.recovering = false">{{ t('Back') }}</button>
      </template>
      <template v-else>
        <button class="btn primary" type="submit" :disabled="form.busy || form.wait.waiting">{{ t('Open') }}</button>
        <button v-if="form.withCode" class="btn" type="button" :disabled="form.busy" @click="useCode(false)">{{ t('Back') }}</button>
      </template>
    </div>
    <p v-if="form.recovering" class="hint">
      {{ t('The recovery key was shown to the owner when the document was made (or when they made a new one). With it you choose a new password; you keep what you were allowed to do.') }}
    </p>
    <template v-else-if="!form.withCode">
      <p v-if="form.takesCodes" class="hint"><button ref="codeLink" class="link" type="button" @click="useCode(true)">{{ t('I have a one-time code') }}</button></p>
      <p v-if="form.canRecover" class="hint"><button class="link" type="button" @click="form.recovering = true">{{ t('I forgot my password') }}</button></p>
      <fieldset v-if="form.docApp && collections.collections.length" class="in-collections">
        <legend>{{ t('In collections') }}</legend>
        <label v-for="c in collections.collections" :key="c.name" class="check">
          <input type="checkbox" :checked="collections.isIn(c.name, chosenKey)" @change="collections.setIn(c.name, chosenKey, ($event.target as HTMLInputElement).checked)" > {{ c.name }}
        </label>
      </fieldset>
      <div class="new" :class="{ wanted: form.startingNew }" data-testid="start-new">
        <h3>{{ t('Or start a new one') }}</h3>
        <div v-if="showsAll" class="kinds" role="radiogroup" :aria-label="t('Kind of the new document')">
          <button
            v-for="a in apps"
            :key="a"
            type="button"
            role="radio"
            class="kind"
            :aria-checked="form.newApp === a"
            @click="form.newApp = a"
          >
            <AppIcon :size="20" :app="a" /> {{ APP_WORDS[a]?.() ?? a }}
          </button>
        </div>
        <button ref="createButton" class="btn" type="button" :disabled="form.busy" @click="form.create">{{ t('Create document') }}</button>
        <p class="hint">{{ t('A new document belongs to whoever creates it first. The password protects this document only (at least 8 characters, with a capital letter, a small letter and a digit).') }}</p>
      </div>
    </template>
  </form>
</template>

<style scoped>
.document-form {
  min-width: 0;
  display: grid;
  gap: 12px;
  align-content: start;
}
form.document-form input {
  width: 100%;
  min-width: 0;
}
.buttons {
  display: flex;
  gap: 10px;
  margin-top: 4px;
}
.hint {
  color: var(--muted);
  font-size: 12px;
  margin: 0;
}
.error {
  color: var(--rose);
  margin: 0;
}
.code {
  letter-spacing: 0.06em;
}
.code[aria-invalid] {
  border-color: var(--rose);
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--app-text); /* --app as literal text fails contrast in dark mode — the owner's 2026-11-06 report */
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}
.new {
  display: grid;
  gap: 10px;
  margin-top: 8px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
/* File ▸ New (D503): the part of the form that makes a new document, marked until the person does something else */
.new.wanted {
  border-top-color: var(--iris);
  box-shadow: inset 3px 0 0 var(--iris);
  padding-left: 10px;
}
h3 {
  font: 600 13px var(--font-ui);
  margin: 0;
}
.kinds {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
}
.kind {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px;
  border: 1px solid var(--line-field);
  border-radius: 9px;
  background: var(--surface);
  color: var(--text);
  font: 500 12.5px var(--font-ui);
  cursor: pointer;
}
.kind[aria-checked='true'] {
  border-width: 2px;
  border-color: var(--text);
  font-weight: 600;
}
.in-collections {
  border: none;
  padding: 0;
  margin: 0;
  display: grid;
  gap: 4px;
}
.in-collections legend {
  font: 500 12px var(--font-ui);
  color: var(--muted);
  margin-bottom: 4px;
}
.check {
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 13px;
}
</style>
