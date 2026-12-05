<script setup lang="ts">
// New layout… (E10.27, mock C): a name and what it is for; the layout starts as a copy of the one the slide follows (or
// of the one being edited) and opens in the editor. A name another layout has is refused in words as it is typed, and
// nothing is made; Cancel makes nothing.
import { computed, onMounted, ref } from 'vue'
import { copySaid, nameRefused } from '~/lib/layout-editor'
import type { SlideSession } from '~/lib/slide-session'
import { useI18n } from '~/lib/i18n'
import Modal from './Modal.vue'

const props = defineProps<{ session: SlideSession; copyOf?: string }>()
const emit = defineEmits<{ close: []; made: [] }>()
const { t } = useI18n()
const session = props.session

const from = computed(() => session.layoutToCopy(props.copyOf))
const name = ref('')
const purpose = ref(from.value?.purpose ?? '')
const typed = ref(false)
const busy = ref(false)
const refused = computed(() => (typed.value ? nameRefused(name.value, session.state.layouts) : null))
const field = ref<HTMLInputElement | null>(null)
onMounted(() => field.value?.focus())

async function make() {
  typed.value = true
  if (busy.value || nameRefused(name.value, session.state.layouts)) return
  busy.value = true
  const made = await session.newLayout(name.value, purpose.value, props.copyOf)
  busy.value = false
  if (made) emit('made')
}
</script>

<template>
  <Modal :title="t('New layout')" :width="460" @close="emit('close')">
    <form class="form" data-testid="new-layout" @submit.prevent="make">
      <label class="field">
        {{ t('Name') }}
        <input
          ref="field"
          v-model="name"
          data-testid="new-layout-name"
          autocomplete="off"
          :aria-invalid="!!refused"
          :aria-describedby="refused ? 'new-layout-refused' : undefined"
          @input="typed = true"
        >
      </label>
      <p v-if="refused" id="new-layout-refused" class="refused" role="alert" data-testid="new-layout-refused">{{ refused }}</p>
      <label class="field">
        {{ t('What is it for?') }}
        <input v-model="purpose" data-testid="new-layout-purpose" autocomplete="off" >
      </label>
      <p v-if="from" class="note">{{ copySaid(from) }}</p>
      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" data-testid="new-layout-make" :disabled="busy || !!refused">{{ t('Make and edit') }}</button>
      </div>
    </form>
  </Modal>
</template>

<style scoped>
.form {
  display: grid;
  gap: 12px;
}
.field {
  display: grid;
  gap: 4px;
}
.note {
  margin: 0;
  color: var(--muted);
}
.refused {
  margin: 0;
  color: var(--danger);
}
.buttons {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
</style>
