<script setup lang="ts">
// Over the whole window, once nothing in it can be worked on any more: what happened, the text to copy, and the way on. For a
// lost file (Taiga #1213) and for who is out of the document (Taiga #1214).
import { onMounted, ref } from 'vue'
import { writeClipboardText } from '~/lib/clipboard'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ title: string; says: string[]; text: () => string; /** Another way on is the main one. */ hasOtherWay?: boolean }>()
const emit = defineEmits<{ leave: [] }>()
const screen = ref<HTMLElement | null>(null)
const copied = ref('')

// Not left on the document behind (E11.6), nor on a button: a person still typing would press it, and leave the last copy.
onMounted(() => screen.value?.focus())

async function copy() {
  copied.value = '' // said again when pressed again
  const done = await writeClipboardText(props.text())
  copied.value = done ? t('The text is on the clipboard.') : t('The browser did not let claudia copy the text.')
}
</script>

<template>
  <div ref="screen" class="gone" tabindex="-1" role="alertdialog" aria-modal="true" aria-labelledby="over-title" aria-describedby="over-says">
    <div class="says">
      <h2 id="over-title">{{ title }}</h2>
      <div id="over-says">
        <p v-for="sentence in says" :key="sentence">{{ sentence }}</p>
      </div>
      <div class="ways">
        <button class="btn" type="button" @click="copy">{{ t('Copy the text') }}</button>
        <button class="btn" :class="{ primary: !hasOtherWay }" type="button" @click="emit('leave')">{{ t('Back to the documents') }}</button>
        <slot />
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
