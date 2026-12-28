<script setup lang="ts">
// Why a file can't be imported, and what helps (mock 1 of E18.10, boards D to G).
import { computed, onMounted, ref } from 'vue'
import { useI18n } from '~/lib/i18n'
import { refusalWords } from '~/lib/import-refusals'
import type { ImportProblem } from '~/lib/import-request'
import TransText from '~/components/ui/TransText.vue'

const { t } = useI18n()

const props = defineProps<{ problem: ImportProblem; name: string }>()
const emit = defineEmits<{ again: []; choose: []; close: [] }>()

const words = computed(() => refusalWords(props.problem, props.name))
const buttons = ref<HTMLElement | null>(null)
onMounted(() => buttons.value?.querySelector('button')?.focus())
</script>

<template>
  <div class="why" role="alert" data-testid="import-refusal">
    <p>
      <template v-for="(sentence, i) in words.says" :key="i">{{ i ? ' ' : '' }}<TransText :text="sentence"><template #name><b><bdi>{{ name }}</bdi></b></template></TransText></template>
    </p>
    <p class="then">{{ words.then }}</p>
    <p class="small">{{ t('No document was made.') }}</p>
  </div>
  <div ref="buttons" class="buttons">
    <button v-if="words.again" class="btn primary" type="button" @click="emit('again')">{{ t('Try again') }}</button>
    <button class="btn" :class="{ primary: !words.again }" type="button" @click="emit('choose')">{{ t('Choose another file…') }}</button>
    <button class="btn" type="button" @click="emit('close')">{{ t('Cancel') }}</button>
  </div>
</template>

<style scoped>
.why {
  display: grid;
  gap: 14px;
}
.why p {
  margin: 0;
  overflow-wrap: anywhere;
}
.why b {
  font-weight: 600;
}
.then,
.small {
  color: var(--muted);
}
.small {
  font-size: 12.5px;
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}
</style>
