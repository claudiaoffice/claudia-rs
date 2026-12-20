<script setup lang="ts">
// The text of a composes window on a device (Taiga #1055): the paragraphs drawn with every edit not answered yet, the
// caret and the selection, keys and clicks handed to the text view. The editor of the cut, as small as the typing
// spike's: typing, Enter, Backspace, Delete, ←/→ with Shift, clicks and pasting. No mock exists for it yet; it takes the
// document's plain text style. Others' carets, held words and previews (#1056) take composes' looks for colleagues in
// the text (`TextEditor.vue`: the zone and the caret with a name).
import { computed, nextTick, ref, watch } from 'vue'
import type { DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'
import { caretName, heldByWords, pendingWordsFor, selectedByWords, stepNoteWords, textNoteWords } from '~/lib/protocol-4/window-words'
import { clickedInPreview, paragraphPieces, type Piece, type PreviewPlace } from '~/lib/protocol-4/text-pieces'
import { markSourcesOf } from '~/lib/protocol-4/mark-sources'
import { windowMarks } from '~/lib/protocol-4/window-marks'
import { scalarsBeforeUnit } from '~/lib/protocol-4/text-units'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()
const props = defineProps<{ session: DeviceComposesSession }>()
const state = props.session.state
const view = props.session.text
const box = ref<HTMLElement | null>(null)

const marks = computed(() => (state.me ? windowMarks(state.paragraphs, markSourcesOf(state, state.me)) : undefined))
const paragraphs = computed(() => paragraphPieces(state.paragraphs, state.caretAt, state.markAt, marks.value))
const note = computed(() => (state.note ? textNoteWords(state.note) : ''))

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
 *  position there (counted in UTF-16, turned into scalar values), in a preview the nearer end of the words it replaces,
 *  else the end of the paragraph clicked. */
function clicked(event: MouseEvent): number | null {
  const point = pointAt(event.clientX, event.clientY)
  const piece = point?.node.parentElement?.closest<HTMLElement>('[data-at]')
  if (point && piece && point.node.nodeType === Node.TEXT_NODE) {
    const text = point.node.textContent ?? ''
    const preview = previewOf(piece)
    if (preview) return clickedInPreview(Number(piece.dataset.at), preview, point.offset)
    return Number(piece.dataset.at) + scalarsBeforeUnit(text, point.offset)
  }
  const paragraph = event.target instanceof Element ? event.target.closest<HTMLElement>('[data-end]') : null
  return paragraph ? Number(paragraph.dataset.end) : null
}

/** The place in a preview a piece of it carries, when it is one. */
function previewOf(piece: HTMLElement): PreviewPlace | null {
  const { atEnd, previewBefore, previewLength } = piece.dataset
  return atEnd ? { end: Number(atEnd), before: Number(previewBefore), length: Number(previewLength) } : null
}

function pointAt(x: number, y: number): { node: Node; offset: number } | null {
  const position = document.caretPositionFromPoint?.(x, y)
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

/** What a piece's mark says, for its title and its description: who holds it, whose words it waits for, else whose
 *  selection it is in. */
function markWords(piece: Piece): string | undefined {
  if (piece.held) return heldByWords(piece.held)
  if (piece.pending) return pendingWordsFor(piece.pending)
  return piece.selectedBy ? selectedByWords(piece.selectedBy) : undefined
}

function pieceClass(piece: Piece) {
  return { selected: piece.selected, held: piece.held, 'selected-by': piece.selectedBy, pending: piece.pending }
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
        <template v-for="piece in paragraph.pieces" :key="piece.key">
          <span v-if="piece.caret" class="caret" aria-hidden="true" data-testid="device-caret" />
          <span v-else-if="piece.peer" class="peer-caret" :style="{ '--c': piece.peer.color }" data-testid="device-peer-caret"
            ><i aria-hidden="true" /><b aria-hidden="true">{{ caretName(piece.peer) }}</b></span
          >
          <span
            v-else
            :class="pieceClass(piece)"
            :style="piece.held || piece.selectedBy ? { '--c': (piece.held ?? piece.selectedBy)!.color } : undefined"
            :title="markWords(piece)"
            :aria-description="markWords(piece)"
            :data-at="piece.at"
            :data-at-end="piece.preview?.end"
            :data-preview-before="piece.preview?.before"
            :data-preview-length="piece.preview?.length"
            :data-testid="piece.held ? 'device-held' : piece.pending ? 'device-pending' : undefined"
            >{{ piece.text }}</span
          >
        </template>
        <br v-if="paragraph.empty">
      </p>
    </div>
    <p class="note" role="status" data-testid="device-text-note">{{ note }}</p>
    <ul class="note steps" role="status" data-testid="device-step-notes">
      <li v-for="stepNote in state.stepNotes" :key="`${stepNote.kind} ${stepNote.step}`">{{ stepNoteWords(stepNote) }}</li>
    </ul>
  </section>
</template>

<style scoped>
.device-text {
  padding: 16px;
}
.text {
  max-width: 40em;
  min-height: 8em;
  padding: 24px 16px 12px; /* room for a name over a caret on the first line */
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
.steps {
  padding: 0;
  list-style: none;
}
/* colleagues in the text: composes' looks (TextEditor.vue), each in the person's colour; a selection is the zone's
   tint with a dashed underline, a look that needs the owner's eye */
.selected-by {
  background: color-mix(in srgb, var(--c) 14%, transparent);
  border-bottom: 1px dashed var(--c); /* a cue that is not colour alone (WCAG 1.4.1) */
}
.held {
  background: color-mix(in srgb, var(--c) 14%, transparent);
  border-bottom: 2px solid var(--c);
  border-radius: 2px;
}
/* the words of a pending step: a dotted underline, the plainest mark that is not colour; needs the owner's eye */
.pending {
  text-decoration: underline dotted var(--muted);
  text-decoration-thickness: 2px;
  text-underline-offset: 3px;
}
.peer-caret {
  position: relative;
  display: inline-block;
  width: 0;
  height: 1em;
  vertical-align: baseline;
  pointer-events: none;
  user-select: none;
}
.peer-caret i {
  position: absolute;
  left: -1px;
  top: -0.2em;
  width: 2px;
  height: 1.45em;
  background: var(--c);
  border-radius: 1px;
}
.peer-caret b {
  position: absolute;
  left: -1px;
  top: -1.6em;
  padding: 0 6px;
  font: 600 11px/18px var(--font-ui);
  color: var(--surface);
  background: var(--c);
  border-radius: 5px 5px 5px 0;
  white-space: nowrap;
}
</style>
