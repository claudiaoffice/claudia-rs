<script setup lang="ts">
// The file of the open document was deleted or replaced (Taiga #1213, D3230): what happened, the text to copy, and the way
// on. Over the whole window, as nothing in it can be worked on any more.
import { computed, onMounted, ref } from 'vue'
import { writeClipboardText } from '~/lib/clipboard'
import { useI18n } from '~/lib/i18n'
import { lostFileWords, newFileOpens, type FileLost } from '~/lib/lost-file'
import type { LostFileActions } from '~/lib/window-session'

const { t } = useI18n()
const props = defineProps<{ why: FileLost; name: string; doc: string; origin: string; lostFile: LostFileActions }>()
const emit = defineEmits<{ leave: [] }>()

const words = computed(() => lostFileWords(props.why, props.name))
const screen = ref<HTMLElement | null>(null)
const opens = ref(false)
const copied = ref('')

onMounted(async () => {
  // Not left on the document behind (E11.6), nor on a button: a person still typing would press it, and leave the last copy.
  screen.value?.focus()
  if (props.why === 'replaced') opens.value = await newFileOpens(props.origin, props.doc)
})

async function copy() {
  copied.value = '' // said again when pressed again
  const done = await writeClipboardText(props.lostFile.text())
  copied.value = done ? t('The text is on the clipboard.') : t('The browser did not let claudia copy the text.')
}
</script>

<template>
  <div ref="screen" class="gone" tabindex="-1" role="alertdialog" aria-modal="true" aria-labelledby="lost-title" aria-describedby="lost-says" data-testid="lost-file">
    <div class="says">
      <h2 id="lost-title">{{ words.title }}</h2>
      <div id="lost-says">
        <p v-for="sentence in words.says" :key="sentence">{{ sentence }}</p>
      </div>
      <div class="ways">
        <button class="btn" type="button" @click="copy">{{ t('Copy the text') }}</button>
        <button class="btn" :class="{ primary: !opens }" type="button" @click="emit('leave')">{{ t('Back to the documents') }}</button>
        <button v-if="opens" class="btn primary" type="button" @click="lostFile.openNew()">{{ t('Open the new file') }}</button>
      </div>
      <p class="copied" role="status">{{ copied }}</p>
    </div>
  </div>
</template>

<style scoped src="../../assets/document-overlays.css"></style>
<style scoped>
.gone:focus {
  outline: none; /* the whole window: a ring around it says nothing */
}
.says {
  max-width: 540px;
  padding: 0 16px;
}
.ways {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 10px;
  margin-top: 16px;
}
.copied {
  min-height: 1.5em;
  color: var(--muted);
}
</style>
