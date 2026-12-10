<script setup lang="ts">
// The tab on the left border of History & Chat, halfway down: a click hides the dock or shows it again. With the dock
// hidden it stays at the window's right edge, where the border was, so there is always something to click. It took the
// place of the "History & chat" button in the top bar. On a narrow screen the dock lies under the document, and the
// tab sits on its top border instead.
import { computed } from 'vue'
import { hintOf } from '~/lib/shortcuts'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = defineProps<{ open: boolean; controls: string }>()
defineEmits<{ toggle: [] }>()

const label = computed(() => (props.open ? t('Hide History & Chat') : t('Show History & Chat')))
const key = hintOf('view.panel')
const tip = computed(() => (key ? `${label.value} (${key})` : label.value))
</script>

<template>
  <button
    type="button"
    class="handle"
    :class="{ open }"
    data-testid="dock-handle"
    :aria-label="label"
    :aria-expanded="open"
    :aria-controls="controls"
    :title="tip"
    @click="$emit('toggle')"
  >
    <svg class="chevron" viewBox="0 0 8 12" width="8" height="12" aria-hidden="true">
      <polyline points="2,2 6,6 2,10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
    </svg>
  </button>
</template>

<style scoped>
/* Inside `.main` (positioned), right on the border: `--dock-width` is where the dock begins, 0 while it is hidden. */
.handle {
  position: absolute;
  top: 50%;
  right: var(--dock-width);
  z-index: 6; /* over the document's own layers, under the floating panels (20 and up) */
  width: 16px;
  height: 48px;
  padding: 0;
  display: grid;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--mist) 28%, transparent);
  border-radius: 8px;
  background: var(--ink); /* the dock's own colour, so the tab reads as part of it */
  color: color-mix(in srgb, var(--mist) 70%, transparent);
  cursor: pointer;
  transform: translate(50%, -50%);
  transition:
    width 0.12s,
    color 0.12s;
}
.handle:not(.open) {
  border-right: 0;
  border-radius: 8px 0 0 8px;
  transform: translate(0, -50%);
}
.handle:hover,
.handle:focus-visible {
  color: var(--mist);
  background: color-mix(in srgb, var(--iris) 40%, var(--ink));
}
@media (min-width: 737px) {
  .handle:not(.open):hover {
    width: 20px;
  }
}
.handle:focus-visible {
  outline: 2px solid var(--iris);
  outline-offset: 2px;
}
.chevron {
  transition: transform 0.12s;
}
.handle:not(.open) .chevron {
  transform: rotate(180deg);
}
/* Narrow (DocumentFrame's 736 px): the dock is the bottom 40 % of `.main`, so the tab lies on its top border. */
@media (max-width: 736px) {
  .handle {
    top: 60%;
    right: auto;
    left: 50%;
    width: 48px;
    height: 16px;
    transform: translate(-50%, -50%);
  }
  .handle:not(.open) {
    top: auto;
    bottom: 0;
    border-right: 1px solid color-mix(in srgb, var(--mist) 28%, transparent);
    border-bottom: 0;
    border-radius: 8px 8px 0 0;
    transform: translate(-50%, 0);
  }
  .chevron {
    transform: rotate(90deg);
  }
  .handle:not(.open) .chevron {
    transform: rotate(-90deg);
  }
}
</style>
