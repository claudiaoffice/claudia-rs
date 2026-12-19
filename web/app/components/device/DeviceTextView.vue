<script setup lang="ts">
// The text of a composes window on a device (Taiga #1055): the paragraphs drawn with every edit not answered yet, the
// caret and the selection, keys and clicks handed to the text view. The editor of the cut, as small as the typing
// spike's: typing, Enter, Backspace, Delete, ←/→ with Shift, clicks and pasting. No mock exists for it yet; it takes the
// document's plain text style. Others' carets, held words and previews are #1056's.
import { computed, nextTick, ref, watch } from 'vue'
import type { DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'
import { textNoteWords } from '~/lib/protocol-4/window-words'
import { paragraphPieces, type Piece } from '~/lib/protocol-4/text-pieces'
import { scalarsBeforeUnit } from '~/lib/protocol-4/text-units'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: DeviceComposesSession }>()
const state = props.session.state
const view = props.session.text
const box = ref<HTMLElement | null>(null)

const paragraphs = computed(() => paragraphPieces(state.paragraphs, state.caretAt, state.markAt))
const note = computed(() => (state.note ? textNoteWords(state.note, state.me?.user ?? '') : ''))

watch(
  () => state.textReady,
  (ready) => {
    if (ready) void nextTick(() => box.value?.focus())
  },
  { immediate: true },
)

function keydown(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return
  if ([...event.key].length === 1) view.type(event.key)
  else if (event.key === 'Enter') view.enter()
  else if (event.key === 'Backspace') view.backspace()
  else if (event.key === 'Delete') view.deleteForward()
  else if (event.key === 'ArrowLeft') view.moveCaret(-1, event.shiftKey)
  else if (event.key === 'ArrowRight') view.moveCaret(1, event.shiftKey)
  else return
  event.preventDefault()
}

function paste(event: ClipboardEvent) {
  const text = event.clipboardData?.getData('text/plain')
  if (text) view.type(text)
  event.preventDefault()
}

/** The place a click points at, in drawn characters from the start: inside a piece of text by the browser's caret
 *  position there (counted in UTF-16, turned into scalar values), else the end of the paragraph clicked. */
function clicked(event: MouseEvent): number | null {
  const point = pointAt(event.clientX, event.clientY)
  const piece = point?.node.parentElement?.closest<HTMLElement>('[data-at]')
  if (point && piece && point.node.nodeType === Node.TEXT_NODE) {
    return Number(piece.dataset.at) + scalarsBeforeUnit(point.node.textContent ?? '', point.offset)
  }
  const paragraph = (event.target as HTMLElement | null)?.closest<HTMLElement>('[data-end]')
  return paragraph ? Number(paragraph.dataset.end) : null
}

function pointAt(x: number, y: number): { node: Node; offset: number } | null {
  const doc = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null }
  const position = doc.caretPositionFromPoint?.(x, y)
  if (position) return { node: position.offsetNode, offset: position.offset }
  const range = document.caretRangeFromPoint?.(x, y)
  return range ? { node: range.startContainer, offset: range.startOffset } : null
}

function mousedown(event: MouseEvent) {
  const at = clicked(event)
  if (at === null) return
  box.value?.focus()
  view.placeCaret(at, event.shiftKey)
  event.preventDefault()
}

function pieceClass(piece: Piece) {
  return { selected: piece.selected }
}
</script>

<template>
  <section class="device-text">
    <div
      ref="box"
      class="text"
      role="textbox"
      aria-multiline="true"
      tabindex="0"
      :aria-label="t('The text of the document')"
      :aria-busy="!state.textReady"
      data-testid="device-text"
      @keydown="keydown"
      @paste="paste"
      @mousedown="mousedown"
    >
      <p v-for="paragraph in paragraphs" :key="paragraph.key" :data-end="paragraph.end" data-testid="device-paragraph">
        <template v-for="piece in paragraph.pieces" :key="piece.at">
          <span v-if="piece.caret" class="caret" aria-hidden="true" data-testid="device-caret" />
          <span v-else :class="pieceClass(piece)" :data-at="piece.at">{{ piece.text }}</span>
        </template>
        <br v-if="paragraph.empty">
      </p>
    </div>
    <p class="note" role="status" data-testid="device-text-note">{{ note }}</p>
  </section>
</template>

<style scoped>
.device-text {
  padding: 16px;
}
.text {
  max-width: 40em;
  min-height: 8em;
  padding: 12px 16px;
  border: 1px solid var(--line);
  border-radius: 4px;
  background: var(--page);
  font: 400 16px/1.5 var(--font-display);
  white-space: pre-wrap;
  cursor: text;
  outline: none;
}
.text:focus-visible {
  border-color: var(--teal);
}
.text p {
  margin: 0;
}
.selected {
  background: color-mix(in srgb, var(--teal) 30%, transparent);
}
.caret {
  display: inline-block;
  width: 0;
  height: 1.2em;
  margin-right: -1px;
  border-left: 1px solid var(--text);
  vertical-align: text-bottom;
}
.text:not(:focus) .caret {
  border-left-color: transparent;
}
.note {
  margin: 6px 0 0;
  font-size: 13px;
  color: var(--muted);
}
</style>
