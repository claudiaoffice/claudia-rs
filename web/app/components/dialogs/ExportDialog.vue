<script setup lang="ts">
// File ▸ Export… (mock 2 of E18.10): the person chooses a format, reads what the file can't hold before it is saved, and is
// told that it is. It knows no file format: `useFileExport` says where the export is, `export-formats.ts` has the formats, and
// `export-loss-words.ts` the words for what is lost.
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { labelOf } from '~/lib/document-choice'
import { SAVES, formatLabel, type ExportFormat } from '~/lib/export-formats'
import { exportReportWords } from '~/lib/export-loss-words'
import { useFileExport } from '~/lib/file-export'
import { useI18n } from '~/lib/i18n'
import { fileSize } from '~/lib/import-formats'
import type { App } from '~/lib/protocol-4.generated'
import type { DocumentWindowSession } from '~/lib/window-session'
import AppIcon from '~/components/ui/AppIcon.vue'
import LossReport from '~/components/ui/LossReport.vue'
import Modal from '~/components/ui/Modal.vue'
import TransText from '~/components/ui/TransText.vue'

const { t } = useI18n()

const props = defineProps<{ session: DocumentWindowSession; app: App; formats: ExportFormat[] }>()
const emit = defineEmits<{ close: [] }>()

const state = props.session.state
const { offered, chosen, phase, losses, size, error, savedTo, fileName, start, saveNow, another, cancel } = useFileExport({
  // A document of a claudia device has an id that nobody typed, and maybe no name.
  name: () => state.name ?? state.doc,
  formats: props.formats,
  session: props.session,
})
onBeforeUnmount(cancel)

const reads = computed(() => phase.value === 'telling' || (phase.value === 'saving' && !!losses.value?.length))
const about = computed(() => `${chosen.value?.kind() ?? ''} · ${phase.value === 'saved' ? fileSize(size.value) : t('not saved yet')}`)
/** What is going on, for the line that is shown and read out. */
const doing = computed(() => {
  if (phase.value === 'making' || phase.value === 'saving') return t('Making the file…')
  if (phase.value !== 'saved') return ''
  return savedTo.value ? t('Saved as {path}.', { path: savedTo.value }) : t('Saved.')
})

const body = ref<HTMLElement | null>(null)
const focusOn = (selector: string) => void nextTick(() => body.value?.querySelector<HTMLElement>(selector)?.focus())
// A new list takes the focus itself, not its button: Enter pressed twice must not save what nobody has read.
watch([reads, losses], ([shown]) => {
  if (shown) focusOn('.report')
})
watch(phase, async (now) => {
  if (now === 'saved') focusOn('.done')
  if (now !== 'choosing') return
  await nextTick()
  if (!body.value?.contains(document.activeElement)) focusOn('select') // the button pressed went with the list
})
</script>

<template>
  <Modal :title="t('Export this document')" :width="460" @close="emit('close')">
    <div ref="body" class="body" data-testid="export-dialog">
      <form v-if="!reads && phase !== 'saved'" class="body" @submit.prevent="start">
        <TransText tag="p" class="lead" :text="SAVES[app]()">
          <template #name><b><bdi>{{ labelOf({ id: state.doc, name: state.name }) }}</bdi></b></template>
        </TransText>
        <label class="field">
          {{ t('Save as') }}
          <select v-model="chosen" data-testid="export-format" :disabled="phase !== 'choosing'">
            <option v-for="format in offered" :key="format.ending" :value="format">{{ formatLabel(format) }}</option>
          </select>
        </label>
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <div class="buttons">
          <button class="btn primary" type="submit" :aria-disabled="phase !== 'choosing'">{{ t('Export') }}</button>
          <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        </div>
      </form>
      <template v-else>
        <div class="file">
          <AppIcon :size="34" :app="app" aria-hidden="true" />
          <div class="about">
            <div id="export-file" class="name">{{ fileName }}</div>
            <div class="meta">{{ about }}</div>
          </div>
        </div>
        <div v-if="reads" class="report" role="group" tabindex="-1" aria-labelledby="export-file" aria-describedby="export-report">
          <div id="export-report" class="body">
            <LossReport :losses="losses ?? []" :words="exportReportWords(app)" way="export" />
          </div>
        </div>
      </template>
      <!-- always on the page, so that a screen reader says what comes into it (BITV 4.1.3) -->
      <div class="said body" role="status" data-testid="export-result">
        <p v-if="doing" :class="phase === 'saved' ? 'saved' : 'doing'">{{ doing }}</p>
        <LossReport v-if="phase === 'saved' && losses?.length === 0" :losses="[]" :words="exportReportWords(app)" way="export" />
      </div>
      <template v-if="reads">
        <p v-if="error" class="error" role="alert">{{ error }}</p>
        <div class="buttons">
          <button class="btn primary" type="button" aria-describedby="export-report" :aria-disabled="phase !== 'telling'" @click="saveNow">{{ t('Save') }}</button>
          <button class="btn" type="button" @click="another">{{ t('Other format…') }}</button>
          <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        </div>
      </template>
      <div v-else-if="phase === 'saved'" class="buttons">
        <button class="btn primary done" type="button" @click="emit('close')">{{ t('Done') }}</button>
      </div>
    </div>
  </Modal>
</template>

<style scoped>
.body {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
}
.said:empty {
  position: absolute;
}
p {
  margin: 0;
  overflow-wrap: anywhere;
}
.lead {
  color: var(--muted);
}
.lead b {
  color: var(--text);
  font-weight: 600;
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
.meta,
.doing {
  color: var(--muted);
  font-size: 12.5px;
}
.report:focus-visible {
  outline-offset: 6px;
  border-radius: 4px;
}
.error {
  color: var(--tint-now); /* rose, lighter in the dark */
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}
.btn[aria-disabled='true'] {
  opacity: 0.45;
  cursor: default;
}
</style>
