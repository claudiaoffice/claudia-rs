<script setup lang="ts">
// New layout… (E10.27, mock C): a name and what it is for; the layout starts as a copy of the one the slide follows (or
// of the one being edited) and opens in the editor. A name another layout has is refused in words as it is typed, and
// nothing is made; Cancel makes nothing. With `naming`, it is New layout from this slide (E10.5): the provisional layout
// the slide follows gets the name and the purpose, and the slide stays where it is.
import { computed, onMounted, ref } from 'vue'
import { copySaid, nameRefused } from '~/lib/layout-editor'
import type { SlideSession } from '~/lib/slide-session'
import { useI18n } from '~/lib/i18n'
import Modal from '~/components/ui/Modal.vue'

const props = defineProps<{ session: SlideSession; copyOf?: string; naming?: boolean }>()
const emit = defineEmits<{ close: []; made: [] }>()
const { t } = useI18n()
const session = props.session

const from = computed(() => (props.naming ? session.offer()?.parent : session.layoutToCopy(props.copyOf)))
/** The names a new name must not have: every layout's but the provisional one being named. */
const others = computed(() => session.state.layouts.filter((l) => !props.naming || l.id !== session.offer()?.provisional.id))
const name = ref('')
const purpose = ref(from.value?.purpose ?? '')
const typed = ref(false)
const busy = ref(false)
const refused = computed(() => (typed.value ? nameRefused(name.value, others.value) : null))
const field = ref<HTMLInputElement | null>(null)
onMounted(() => field.value?.focus())

async function make() {
  typed.value = true
  if (busy.value || nameRefused(name.value, others.value)) return
  busy.value = true
  const made = props.naming ? await session.nameLayout(name.value, purpose.value) : await session.newLayout(name.value, purpose.value, props.copyOf)
  busy.value = false
  if (made) emit('made')
}
</script>

<template>
  <Modal :title="naming ? t('New layout from this slide') : t('New layout')" :width="460" @close="emit('close')">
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
      <p v-if="naming" class="note">{{ t('This slide follows the new layout; the other slides keep theirs.') }}</p>
      <p v-else-if="from" class="note">{{ copySaid(from) }}</p>
      <div class="buttons">
        <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
        <button class="btn primary" type="submit" data-testid="new-layout-make" :disabled="busy || !!refused">{{ naming ? t('Make') : t('Make and edit') }}</button>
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
