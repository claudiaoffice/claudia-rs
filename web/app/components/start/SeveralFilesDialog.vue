<script setup lang="ts">
// A document with several files (Taiga #1212, D3229; `design/connection-indicator.penpot`, "Several files"): merge them, or
// go on with one, the others set aside. One question, asked as the document is opened. Merging is not built yet, so the
// file in use is chosen beforehand; when claudia has used none, the person chooses.
import { computed, ref, watch } from 'vue'
import { useI18n } from '~/lib/i18n'
import { fileWords, type SeveralFiles } from '~/lib/several-files'
import Modal from '~/components/ui/Modal.vue'

const { t } = useI18n()

const props = defineProps<{ name: string; asked: SeveralFiles; busy: boolean; error: string }>()
const emit = defineEmits<{ close: []; open: [file: string] }>()

const way = ref<'merge' | 'one'>('one')
const inUse = () => props.asked.files.find((file) => file.in_use)?.name ?? ''
const file = ref(inUse())
const notBuilt = ref(false)
const count = computed(() => props.asked.files.length)

// Asked again, as the files changed: a choice that is still there stays.
watch(
  () => props.asked,
  ({ files }) => {
    if (!files.some((each) => each.name === file.value)) file.value = inUse()
  },
)
watch([way, file], () => (notBuilt.value = false))

function submit() {
  if (props.busy) return
  if (way.value === 'merge') notBuilt.value = true
  else if (file.value) emit('open', file.value)
}
</script>

<template>
  <Modal :title="t('“{name}” has {count} files', { name, count })" :width="500" @close="emit('close')">
    <form class="form" data-testid="several-files" @submit.prevent="submit">
      <p class="lead">
        {{
          count === 2
            ? t('Two files in {folder} are copies of this document, and may differ. claudia needs one to work on.', { folder: asked.folder })
            : t('{count} files in {folder} are copies of this document, and may differ. claudia needs one to work on.', { count, folder: asked.folder })
        }}
      </p>
      <fieldset class="ways">
        <legend class="sr-only">{{ t('How to go on') }}</legend>
        <label class="way" :class="{ on: way === 'merge' }">
          <input v-model="way" type="radio" name="way" value="merge" aria-describedby="merge-says" >
          <span class="words">
            <span class="name">{{ count === 2 ? t('Merge both into one') : t('Merge all {count} into one', { count }) }}</span>
            <span id="merge-says" class="says">{{ t('What was written in any of them is kept') }}</span>
          </span>
        </label>
        <div class="way" :class="{ on: way === 'one' }">
          <input id="way-one" v-model="way" type="radio" name="way" value="one" aria-describedby="one-says" >
          <div class="words">
            <label for="way-one" class="name">{{ t('Go on with one file') }}</label>
            <span id="one-says" class="says">
              {{
                count === 2
                  ? t('The other file is moved to the folder “{aside}” in {folder}. Nothing is deleted.', { aside: asked.set_aside, folder: asked.folder })
                  : t('The other {others} files are moved to the folder “{aside}” in {folder}. Nothing is deleted.', { others: count - 1, aside: asked.set_aside, folder: asked.folder })
              }}
            </span>
            <span class="field">
              <select v-model="file" name="file" :aria-label="t('File to go on with')" @change="way = 'one'">
                <option value="" disabled>{{ t('Choose a file…') }}</option>
                <option v-for="each in asked.files" :key="each.name" :value="each.name">{{ fileWords(each) }}</option>
              </select>
            </span>
          </div>
        </div>
      </fieldset>
      <p v-if="notBuilt || error" class="error" role="alert">{{ notBuilt ? t('This is not in this build yet.') : error }}</p>
      <div class="buttons">
        <button class="btn primary" type="submit" :disabled="busy || (way === 'one' && !file)">{{ t('Open') }}</button>
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
}
.lead {
  margin: 0;
}
.ways {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 8px;
  margin: 0;
  padding: 0;
  border: none;
}
.way {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid var(--line-field);
  border-radius: 12px;
}
.way.on {
  border-color: var(--app);
  /* Not --app-soft, which stays light in dark colours. */
  background: color-mix(in srgb, var(--app) 12%, var(--surface));
}
.way input {
  flex: none;
  margin: 3px 0 0;
  accent-color: var(--app);
}
.words {
  display: grid;
  flex: 1;
  grid-template-columns: minmax(0, 1fr);
  gap: 2px;
}
.name {
  font-weight: 500;
}
.says {
  color: var(--muted);
  font-size: 13px;
}
.field {
  margin-top: 8px;
}
.field select {
  width: 100%;
  text-overflow: ellipsis;
}
.error {
  margin: 0;
  color: var(--rose);
}
.buttons {
  display: flex;
  gap: 10px;
}
</style>
