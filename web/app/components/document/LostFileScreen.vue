<script setup lang="ts">
// The file of the open document was deleted or replaced (Taiga #1213, D3230): what happened, the text to copy, and the way
// on.
import { computed, onMounted, ref } from 'vue'
import TextToCopyScreen from '~/components/document/TextToCopyScreen.vue'
import { useI18n } from '~/lib/i18n'
import { lostFileWords, newFileOpens, type FileLost } from '~/lib/lost-file'
import type { LostFileActions } from '~/lib/window-session'

const { t } = useI18n()
const props = defineProps<{ why: FileLost; name: string; doc: string; origin: string; lostFile: LostFileActions }>()
const emit = defineEmits<{ leave: [] }>()

const words = computed(() => lostFileWords(props.why, props.name))
const opens = ref(false)

onMounted(async () => {
  if (props.why === 'replaced') opens.value = await newFileOpens(props.origin, props.doc)
})
</script>

<template>
  <TextToCopyScreen v-bind="words" :text="lostFile.text" :has-other-way="opens" data-testid="lost-file" @leave="emit('leave')">
    <button v-if="opens" class="btn primary" type="button" @click="lostFile.openNew()">{{ t('Open the new file') }}</button>
  </TextToCopyScreen>
</template>
