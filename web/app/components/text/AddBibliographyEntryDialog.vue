<script setup lang="ts">
// Bibliography ▸ Add Entry… (E9.15 slice 1, D2181): one entry, pasted or typed as BibTeX, added to the bibliography of
// the text as it is (D2183). What the server refuses (not one entry, a citation key the bibliography has, D2184) is
// said here, under the field, so that it can be put right; the dialog stays open until the entry is added.
import { onMounted, ref } from 'vue'
import type { ComposesWindowSession } from '~/lib/window-session'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: ComposesWindowSession }>()
const emit = defineEmits<{ close: [] }>()

const bibtex = ref('')
const problem = ref('')
const busy = ref(false)
const field = ref<HTMLTextAreaElement | null>(null)

onMounted(() => field.value?.focus())

async function add() {
  if (!bibtex.value.trim()) return
  busy.value = true
  try {
    const refusal = await props.session.addBibliographyEntry(bibtex.value)
    if (refusal === null) return emit('close')
    problem.value = refusal // '' when the session has said why elsewhere
    field.value?.focus()
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Modal :title="t('Add bibliography entry')" :width="600" @close="emit('close')">
    <form novalidate data-testid="bibliography-add-dialog" @submit.prevent="add">
      <label class="field">
        {{ t('BibTeX entry') }}
        <textarea
          ref="field"
          v-model="bibtex"
          rows="10"
          spellcheck="false"
          autocomplete="off"
          :placeholder="'@article{key,\n  author = {…},\n  title  = {…},\n  year   = {…}\n}'"
          :aria-invalid="problem ? 'true' : undefined"
          :aria-describedby="problem ? 'bibtex-problem' : 'bibtex-hint'"
          @input="problem = ''"
        />
      </label>
      <p id="bibtex-hint" class="hint">{{ t('Paste one entry, as a .bib file or a reference manager writes it. It is kept exactly as you give it.') }}</p>
      <p v-if="problem" id="bibtex-problem" class="error" role="alert">{{ problem }}</p>
      <div class="buttons">
        <button class="btn primary" type="submit" :disabled="busy || !bibtex.trim()">{{ t('Add Entry') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
form {
  display: grid;
  gap: 12px;
}
textarea {
  font-family: var(--font-mono);
  font-size: 13px;
  color: var(--text);
  background: var(--surface);
  border: 1px solid var(--line-field);
  border-radius: 8px;
  padding: 8px 10px;
  resize: vertical;
}
.hint {
  margin: 0;
  color: var(--muted);
  font-size: 12px;
}
.error {
  margin: 0;
  color: var(--danger-dark);
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
