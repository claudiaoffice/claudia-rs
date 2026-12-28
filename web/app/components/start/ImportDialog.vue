<script setup lang="ts">
// Importing a file (mock 1 of E18.10): what won't come along is part of the dialog that asks for the name, so there is no
// second question. It knows no app and no file format: `useFileImport` says where the import is, and the words are in
// `import-formats.ts`, `import-loss-words.ts` and `import-refusals.ts`.
import { computed, type UnwrapNestedRefs } from 'vue'
import type { FileImport } from '~/lib/file-import'
import { useI18n } from '~/lib/i18n'
import ImportForm from '~/components/start/ImportForm.vue'
import ImportRefusal from '~/components/start/ImportRefusal.vue'
import Modal from '~/components/ui/Modal.vue'

const { t } = useI18n()

const props = defineProps<{ imports: UnwrapNestedRefs<FileImport>; user: string }>()
const emit = defineEmits<{ choose: [] }>()

const name = computed(() => props.imports.file?.name ?? '')
/** What is going on, for the line that is shown and read out. */
const doing = computed(() => {
  if (props.imports.phase === 'reading') return t('Reading {name}…', { name: name.value })
  return props.imports.phase === 'making' ? t('Making the document…') : ''
})
const percent = computed(() => Math.round(props.imports.sent * 100))
</script>

<template>
  <Modal :title="imports.problem ? t('This file can’t be imported') : t('Import a file')" :width="imports.problem ? 340 : 460" @close="imports.cancel()">
    <ImportRefusal v-if="imports.problem" :problem="imports.problem" :name="name" @again="imports.again()" @choose="emit('choose')" @close="imports.cancel()" />
    <ImportForm
      v-else-if="imports.told"
      :told="imports.told"
      :user="user"
      :making="imports.phase === 'making'"
      :error="imports.error"
      @import="imports.importAs"
      @close="imports.cancel()"
    />
    <!-- Once the whole file is with the device nobody knows how long reading it takes: a bar without a value moves. -->
    <progress v-else class="bar" :aria-label="t('Reading {name}…', { name })" max="100" :value="percent < 100 ? percent : undefined" />
    <p class="doing" role="status">{{ doing }}</p>
    <div v-if="!imports.problem && !imports.told" class="buttons">
      <button class="btn" type="button" @click="imports.cancel()">{{ t('Cancel') }}</button>
    </div>
  </Modal>
</template>

<style scoped>
.bar {
  width: 100%;
  accent-color: var(--app);
}
.doing {
  margin: 0;
  color: var(--muted);
  font-size: 12.5px;
  overflow-wrap: anywhere;
}
.doing:empty {
  position: absolute;
}
.buttons {
  display: flex;
}
</style>
