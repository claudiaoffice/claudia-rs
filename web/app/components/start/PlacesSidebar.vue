<script setup lang="ts">
// The side of the front page: the places a person knows (`ServerList`), and her collections (`CollectionList`).
import type { Reactive } from 'vue'
import type { Collections } from '~/lib/collections'
import { useI18n } from '~/lib/i18n'
import type { ServerList as Servers } from '~/lib/server-list'

defineProps<{ servers: Reactive<Servers>; collections: Reactive<Collections>; origin: string }>()
const { t } = useI18n()
</script>

<template>
  <nav class="servers" :aria-label="t('My places and collections')">
    <ServerList :servers="servers" :origin="origin" />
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
