<script setup lang="ts">
// The strip under the slide (E10.5, D1533, mock A in `notes/mockups/creates-layouts-offer.svg`): a change on the slide to
// a box that takes a placeholder put the slide on a provisional layout of its own. The strip says so and offers to make
// the change on the layout for every slide that follows it instead, to keep it as a new layout with a name, or to take
// it back. There is no "only this slide": no slide differs from its layout. A region with a heading of its own, so a
// screen reader finds it; every button is in the tab order (BITV).
import { computed } from 'vue'
import { offerSaid, updateSaid, type Offer } from '~/lib/layout-offer'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{ offer: Offer; readonly: boolean }>()
const emit = defineEmits<{ update: []; name: []; undo: [] }>()
const { t } = useI18n()

const said = computed(() => offerSaid(props.offer))
const update = computed(() => updateSaid(props.offer))
</script>

<template>
  <section class="offer" role="region" :aria-label="t('Layout changed')" data-testid="layout-offer">
    <p class="said">{{ said }}</p>
    <div class="buttons">
      <button class="btn primary" type="button" data-testid="offer-update" :disabled="readonly" @click="emit('update')">{{ update }}</button>
      <button class="btn" type="button" data-testid="offer-name" :disabled="readonly" @click="emit('name')">{{ t('New layout from this slide') }}</button>
      <button class="btn" type="button" data-testid="offer-undo" :disabled="readonly" @click="emit('undo')">{{ t('Undo') }}</button>
    </div>
  </section>
</template>

<style scoped>
.offer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  margin: 8px 16px 0;
  padding: 10px 14px;
  border: 1px solid var(--app);
  border-radius: 10px;
  background: var(--surface);
}
.said {
  flex: 1 1 280px;
  margin: 0;
  font-size: 13.5px;
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
</style>
