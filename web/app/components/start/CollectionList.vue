<script setup lang="ts">
// The collections of the start page's sidebar (D443, CODE-39): choose one to show it, drop a document on one to put
// it in, "+ New collection". What they hold is `useCollections`'s; this only shows it.
import { ref, type Reactive } from 'vue'
import type { Collections } from '~/lib/collections'
import { useI18n } from '~/lib/i18n'

const props = defineProps<{ collections: Reactive<Collections> }>()
const { t } = useI18n()

/** The name typed for a new collection; `null` while its form is closed. */
const newName = ref<string | null>(null)
/** The collection a document is dragged over. */
const dropTarget = ref<string | null>(null)

function make() {
  props.collections.make(newName.value ?? '')
  newName.value = null
}

function dropOn(name: string, event: DragEvent) {
  dropTarget.value = null
  props.collections.dropOn(name, event)
}
</script>

<template>
  <div class="servers-title collections-title">{{ t('Collections') }}</div>
  <ul class="collections">
    <li v-for="c in collections.collections" :key="c.name">
      <button
        type="button"
        class="server"
        :class="{ target: dropTarget === c.name }"
        :aria-current="collections.shown === c.name ? 'true' : undefined"
        :title="collections.shown === c.name ? t('Shown now. Choose it again, or Esc, to see all documents.') : undefined"
        @click="collections.show(c.name)"
        @dragover.prevent.stop="dropTarget = c.name"
        @dragleave="dropTarget = null"
        @drop.prevent.stop="dropOn(c.name, $event)"
      >
        <svg width="12" height="15" viewBox="0 0 12 15" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M1 1h10v13l-5-4-5 4z" /></svg>
        <span class="server-text"><span class="server-name">{{ c.name }}</span></span>
        <span class="count">{{ collections.countIn(c.entries) }}</span>
      </button>
      <button type="button" class="server-action" :title="t('Remove collection {name}', { name: c.name })" :aria-label="t('Remove collection {name}', { name: c.name })" @click="collections.drop(c.name)">×</button>
    </li>
  </ul>
  <button v-if="newName === null" type="button" class="connect-start" @click="newName = ''">{{ t('+ New collection') }}</button>
  <form v-else class="connect-form" @submit.prevent="make">
    <input v-model="newName" :aria-label="t('Name of the collection')" :placeholder="t('Finance')" autofocus >
    <div class="connect-buttons">
      <button type="submit" class="btn primary small">{{ t('Make') }}</button>
      <button type="button" class="btn small" @click="newName = null">{{ t('Cancel') }}</button>
    </div>
  </form>
  <p class="hint kept">{{ t('Mine and the collections are kept on this computer only.') }}</p>
</template>

<style scoped src="~/assets/start-sidebar.css"></style>
<style scoped>
.collections-title {
  margin-top: 18px;
}
.collections svg {
  flex: none;
  color: var(--muted);
}
.count {
  font: 11.5px var(--font-ui);
  color: var(--muted);
}
.server.target {
  outline: 2px dashed var(--app);
}
.kept {
  margin-top: auto;
  padding: 16px 8px 4px;
}
</style>
