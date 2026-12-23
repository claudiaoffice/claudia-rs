<script setup lang="ts">
// The notice on opening (E3.13 slice i, `fonts-10-replace-and-notice.svg` A; D1051, which replaces the banner of D1306):
// one line under the header bar, only when a page may break differently (a font missing or in another version; a
// same-width stand-in is quiet), with a way to Fonts… and Dismiss. Once dismissed it stays away for this person and
// this document (kept in this browser, like the AI mode); another person still sees it. It looks again whenever what
// Fonts… says may have changed, and goes once nothing may break differently.
import { computed, onMounted, ref, watch } from 'vue'
import type { DocumentWindowSession } from '~/lib/window-session'
import { dismissNotice, noticeDismissed, noticeSentence, type FontRow } from '~/lib/fonts-in-document'
import { useI18n } from '~/lib/i18n'
import { safeStorage } from '~/lib/storage'

const { t } = useI18n()
const props = defineProps<{ session: DocumentWindowSession }>()
const emit = defineEmits<{ fonts: [] }>()

const state = props.session.state
const rows = ref<FontRow[]>([])
const dismissed = ref(false)
const said = computed(() => (dismissed.value ? null : noticeSentence(rows.value)))

async function look() {
  if (!dismissed.value) rows.value = (await props.session.fontsInDocument()).fonts
}
onMounted(async () => {
  dismissed.value = noticeDismissed(state.host, state.doc, state.me.user, safeStorage())
  await look()
})
// a Get, a pin, another style, the server's fonts: what may break differently is asked again, and the notice goes
// once nothing may
watch(() => state.fontsChanged, look)

function dismiss() {
  dismissNotice(state.host, state.doc, state.me.user, safeStorage())
  dismissed.value = true
}
</script>

<template>
  <div role="status">
    <div v-if="said" class="notice" data-testid="font-notice">
      <span aria-hidden="true">△</span>
      <span class="said">{{ said }}</span>
      <button type="button" class="btn" @click="dismiss">{{ t('Dismiss') }}</button>
      <button type="button" class="btn primary" @click="emit('fonts')">{{ t('Fonts…') }}</button>
    </div>
  </div>
</template>

<style scoped>
.notice {
  display: flex;
  gap: 12px;
  align-items: center;
  padding: 6px 12px;
  background: color-mix(in srgb, var(--apricot) 28%, var(--surface));
  color: var(--text);
  font-size: 13px;
}
.said {
  flex: 1;
}
</style>
