<script setup lang="ts">
// Server settings ▸ Fonts ▸ Remove collection… (D1805; board `notes/mockups/fonts-11-get-from-a-font-source.svg`,
// panel E): says before anything happens what is deleted from the server's disk, and how many documents open now ask
// for the collection's fonts (a count, never which, D1804). Cancel has the focus, as for one file on board fonts-8;
// the destructive button is second, in the destructive red (`.btn.danger`).
import { onMounted, ref } from 'vue'
import { removalDeleted, removalTitle, removalWords, type FontCollectionView, type RemovalPreview } from '~/lib/admin-fonts'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

// `changed`: why the dialog asks again, when what removing deletes changed while the server waited (edge case 22)
const props = defineProps<{ collection: FontCollectionView; preview: RemovalPreview; gettingOn: boolean; changed?: string }>()
const emit = defineEmits<{ remove: []; close: [] }>()

const cancel = ref<HTMLButtonElement | null>(null)
// the Modal inside has opened the dialog by now (a child is mounted first), which put the focus on its first control
onMounted(() => cancel.value?.focus())
</script>

<template>
  <Modal :title="removalTitle(props.collection, t)" @close="emit('close')">
    <p class="changed" role="status" data-testid="removal-changed">{{ props.changed ?? '' }}</p>
    <div class="words" data-testid="removal-words">
      <p>{{ removalWords(props.collection, props.preview, props.gettingOn, t).join(' ') }}</p>
      <p class="deleted" data-testid="removal-deleted">{{ removalDeleted(props.preview, t) }}</p>
    </div>
    <div class="buttons">
      <button ref="cancel" class="btn" type="button" data-testid="removal-cancel" @click="emit('close')">{{ t('Cancel') }}</button>
      <button class="btn danger" type="button" data-testid="removal-confirm" @click="emit('remove')">{{ t('Remove collection') }}</button>
    </div>
  </Modal>
</template>

<style scoped>
.words p {
  margin: 0 0 10px;
}
.changed:empty {
  margin: 0; /* there, empty, before it has anything to say (a live region, BITV 4.1.3) */
}
.changed {
  margin: 0 0 10px;
  font-weight: 600;
}
.deleted {
  font-weight: 600;
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
