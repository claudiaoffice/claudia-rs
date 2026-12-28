<script setup lang="ts">
// The side of the front page: this place (`ThisPlace`), the others (`OtherPlaces`), and the person's collections (`CollectionList`).
import type { Reactive } from 'vue'
import { ref } from 'vue'
import type { Collections } from '~/lib/collections'
import { useI18n } from '~/lib/i18n'

defineProps<{
  collections: Reactive<Collections>
  /** The place whose documents are shown, by its id; `null` for this one. */
  shown: string | null
}>()
/** The person chose a place, which may be the one shown before a collection was. */
const emit = defineEmits<{ show: [id: string | null] }>()
const { t } = useI18n()
const own = ref<{ focus: () => void } | null>(null)

/** The place that was changed is gone, and what had the focus with it. */
function removed() {
  own.value?.focus()
}
</script>

<template>
  <nav class="servers" :aria-label="t('My places and collections')">
    <ThisPlace ref="own" :shown="shown === null && collections.shown === null" @show="emit('show', null)" />
    <OtherPlaces :shown="collections.shown === null ? shown : null" @show="emit('show', $event)" @removed="removed" />
    <CollectionList :collections="collections" />
  </nav>
</template>

<style scoped>
.servers {
  width: 240px;
  flex: none;
  padding: 14px 10px;
  background: var(--mist);
  border-right: 1px solid var(--line);
  display: flex;
  flex-direction: column;
}
@media (max-width: 736px) {
  .servers {
    width: 100%;
    border-right: none;
    border-bottom: 1px solid var(--line);
  }
}
</style>
