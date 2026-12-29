<script setup lang="ts">
// What the import dialog asks, and what won't come along (mock 1 of E18.10, boards A to C).
import { nextTick, onMounted, ref, watch } from 'vue'
import type { ImportError, NewDocumentFields } from '~/lib/file-import'
import { useI18n } from '~/lib/i18n'
import { FORMAT_WORDS, MADE_OF_IT, fileSize } from '~/lib/import-formats'
import { importReportWords } from '~/lib/import-loss-words'
import type { FileToImport } from '~/lib/protocol-4.generated'
import AppIcon from '~/components/ui/AppIcon.vue'
import LossReport from '~/components/ui/LossReport.vue'
import PasswordInput from '~/components/ui/PasswordInput.vue'

const { t } = useI18n()

const props = defineProps<{ told: FileToImport; user: string; making: boolean; error: ImportError | null }>()
const emit = defineEmits<{ import: [fields: NewDocumentFields]; close: [] }>()

const fields = ref<NewDocumentFields>({ name: props.told.suggested_name, user: props.user, password: '' })
const form = ref<HTMLFormElement | null>(null)

function focusOn(selector: string) {
  form.value?.querySelector<HTMLElement>(selector)?.focus()
}
onMounted(() => {
  focusOn('[name=import-name]')
  form.value?.querySelector<HTMLInputElement>('[name=import-name]')?.select()
})
// Import was off while the document was being made, which took the focus from it.
watch(
  () => props.error,
  (error) => {
    if (error) void nextTick(() => { focusOn(error.ofPassword ? '[name=import-password]' : '[type=submit]') })
  },
)

function submit() {
  if (!props.making) emit('import', { ...fields.value })
}
</script>

<template>
  <form ref="form" class="form" data-testid="import-form" @submit.prevent="submit">
    <div class="file">
      <AppIcon :size="34" :app="told.app" aria-hidden="true" />
      <div class="about">
        <div class="name">{{ told.name }}</div>
        <div class="meta">{{ FORMAT_WORDS[told.format].kind() }} · {{ fileSize(told.size) }}</div>
      </div>
    </div>
    <p class="lead">{{ MADE_OF_IT[told.app]() }}</p>
    <label class="field">{{ t('Name') }}<input v-model="fields.name" name="import-name" autocomplete="off" required :readonly="making" ></label>
    <div class="two">
      <label class="field">{{ t('Your name') }}<input v-model="fields.user" name="import-user" autocomplete="username" required :readonly="making" ></label>
      <label class="field">
        {{ t('Password') }}
        <PasswordInput
          v-model="fields.password"
          name="import-password"
          autocomplete="new-password"
          required
          :readonly="making"
          :aria-invalid="error?.ofPassword ? 'true' : undefined"
          :aria-describedby="error?.ofPassword ? 'import-error' : undefined"
        />
      </label>
    </div>
    <!-- Whoever goes from field to field with a screen reader passes over the report: the button they press reads it out. -->
    <div id="import-report" class="report">
      <LossReport :losses="told.losses" :words="importReportWords()" way="import" />
      <p class="small">{{ t('Everyone on this document will see that it came from {name}.', { name: told.name }) }}</p>
    </div>
    <p v-if="error" id="import-error" class="error" role="alert">{{ error.words }}</p>
    <div class="buttons">
      <button class="btn primary" type="submit" aria-describedby="import-report" :disabled="making">{{ t('Import') }}</button>
      <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
    </div>
  </form>
</template>

<style scoped>
.form,
.report {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
}
.file {
  display: flex;
  gap: 12px;
  align-items: center;
}
.about {
  min-width: 0;
}
.name {
  font-weight: 600;
  overflow-wrap: anywhere;
}
.meta {
  color: var(--muted);
  font-size: 12px;
}
.lead,
.small,
.error {
  margin: 0;
  overflow-wrap: anywhere;
}
.lead {
  color: var(--muted);
}
.small {
  color: var(--muted);
  font-size: 12.5px;
}
.error {
  color: var(--tint-now); /* rose, lighter in the dark */
}
.two {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 12px;
}
.form input {
  min-width: 0;
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
