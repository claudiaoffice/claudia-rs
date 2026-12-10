<script setup lang="ts">
// The field a cell is typed in, drawn over the cell by `SheetGrid.vue` (which gives it its place as `style`). It takes
// the keyboard when it appears, with the caret after what is there; it reports what is typed and where the caret
// stands (the formula bar and the pointing at references follow both), and Enter, Tab and Escape end it
// (`lib/grid-keys.ts`). Its keys stay its own: none reaches the grid.
import { onMounted, ref } from 'vue'
import { editorKeyAction, type CommitDirection } from '~/lib/grid-keys'
import { useI18n } from '~/lib/i18n'

defineProps<{ text: string }>()
const emit = defineEmits<{
  /** What the field holds now. */
  typed: [text: string]
  caret: [position: number]
  /** Keep what was typed and move the selection that way. */
  commit: [to: CommitDirection]
  /** Take back what was typed. */
  cancel: []
}>()

const { t } = useI18n()
const field = ref<HTMLInputElement | null>(null)

onMounted(() => {
  const input = field.value
  if (!input) return
  input.focus()
  input.setSelectionRange(input.value.length, input.value.length)
})

function reportCaret() {
  const position = field.value?.selectionStart
  if (position !== null && position !== undefined) emit('caret', position)
}
function onInput() {
  emit('typed', field.value?.value ?? '')
  reportCaret()
}
function onKey(event: KeyboardEvent) {
  event.stopPropagation()
  const action = editorKeyAction(event)
  if (!action) return
  event.preventDefault()
  if (action.kind === 'commit') emit('commit', action.to)
  else emit('cancel')
}
</script>

<template>
  <input
    ref="field"
    data-editing
    class="editor mono"
    :value="text"
    spellcheck="false"
    autocomplete="off"
    :aria-label="t('editing cell')"
    @input="onInput"
    @keyup="reportCaret"
    @click="reportCaret"
    @keydown="onKey"
  >
</template>

<style scoped>
.editor {
  position: absolute;
  z-index: 3;
  border: 2px solid var(--app);
  background: var(--surface);
  padding: 0 6px;
  font-size: 13px;
  outline: none;
  user-select: text;
}
</style>
