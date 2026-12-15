<script setup lang="ts">
// The band over a layout open in the editor (E10.27, mock B): which layout, how many slides follow it and who else is
// on it (D1547), that changes reach them all, and Done; under it, what the layout is for. Nobody locks a layout: the
// band only says who else is here.
import { computed, ref, watch } from 'vue'
import { editingSaid, followersSaid } from '~/lib/layout-editor'
import type { SlideSession } from '~/lib/slide-session'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{ session: SlideSession }>()
const emit = defineEmits<{ done: [] }>()
const { t } = useI18n()
const session = props.session
const state = session.state

const layout = computed(() => session.editedLayout())
const purpose = ref('')
const writing = ref(false)
// what the document says, unless the person is writing: then a colleague's change waits (nothing changes under one's hands)
watch(
  () => layout.value?.purpose ?? '',
  (now) => {
    if (!writing.value) purpose.value = now
  },
  { immediate: true },
)
async function commit() {
  writing.value = false
  if (layout.value && purpose.value.trim() !== layout.value.purpose) await session.describeLayout(purpose.value.trim())
}
function undo(event: KeyboardEvent) {
  purpose.value = layout.value?.purpose ?? ''
  writing.value = false
  ;(event.target as HTMLInputElement).blur()
}
</script>

<template>
  <div v-if="layout" class="band-wrap">
    <div class="band" role="region" :aria-label="t('Layout editor')" data-testid="layout-band">
      <strong>{{ editingSaid(layout) }}</strong>
      <span class="said" data-testid="layout-followers" aria-live="polite">{{ followersSaid(layout, session.othersOnLayout()) }}</span>
      <button type="button" class="btn primary" data-testid="layout-done" @click="emit('done')">{{ t('Done') }}</button>
    </div>
    <label class="purpose">
      <span>{{ t('What is it for?') }}</span>
      <input
        v-model="purpose"
        type="text"
        data-testid="layout-purpose"
        :readonly="session.readOnly"
        @focus="writing = true"
        @blur="commit"
        @keydown.enter.prevent="($event.target as HTMLInputElement).blur()"
        @keydown.escape.stop.prevent="undo"
      >
    </label>
    <span class="sr" aria-live="polite">{{ state.editing ? editingSaid(layout) : '' }}</span>
  </div>
</template>

<style scoped>
.band {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 12px;
  background: var(--purpose-input);
  color: var(--ink);
  border-bottom: 1px solid var(--line);
}
.said {
  flex: 1;
  color: color-mix(in srgb, var(--ink) 70%, transparent);
}
.purpose {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  color: var(--muted);
}
.purpose input {
  width: min(28rem, 60%);
}
.sr {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
}
</style>
