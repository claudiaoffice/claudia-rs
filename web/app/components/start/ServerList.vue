<script setup lang="ts">
// My places (CODE-39): the servers of the start page's sidebar, with Rename, Manage… and "+ Connect to a server…".
// What they are and how connecting works is `useServerList`'s; this only shows it.
import { useI18n } from '~/lib/i18n'
import { ref, type Reactive } from 'vue'
import type { Bookmark } from '~/lib/server-bookmarks'
import { hostOf, type ServerList } from '~/lib/server-list'

const props = defineProps<{
  servers: Reactive<ServerList>
  /** The server this page is on. */
  origin: string
}>()
const { t } = useI18n()

/** The bookmark being renamed, and the name typed for it. */
const renaming = ref<string | null>(null)
const renameText = ref('')
/** "+ Connect to a server…" is open, and the address typed in it. */
const connecting = ref(false)
const address = ref('')

function startRename(bookmark: Bookmark) {
  renaming.value = bookmark.origin
  renameText.value = bookmark.label
}

function commitRename() {
  if (renaming.value) props.servers.rename(renaming.value, renameText.value)
  renaming.value = null
}

function startConnect() {
  connecting.value = true
  address.value = ''
  props.servers.startConnect()
}
</script>

<template>
  <div class="servers-title">{{ t('My places') }}</div>
  <ul>
    <li v-for="b in servers.bookmarks" :key="b.origin">
      <input
        v-if="renaming === b.origin"
        v-model="renameText"
        class="rename"
        :aria-label="t('Rename {server}', { server: b.label })"
        autofocus
        @keydown.enter="commitRename"
        @keydown.escape="renaming = null"
        @blur="commitRename"
      >
      <template v-else>
        <button type="button" class="server" :aria-current="b.origin === origin ? 'true' : undefined" :disabled="servers.connectPending" @click="servers.switchTo(b)">
          <span class="server-dot" :class="{ current: b.origin === origin }" aria-hidden="true" />
          <span class="server-text">
            <span class="server-name">{{ b.label }}</span>
            <span class="server-host">{{ hostOf(b.origin) }}</span>
          </span>
        </button>
        <button v-if="!b.local" type="button" class="server-action" :title="t('Rename')" :aria-label="t('Rename {server}', { server: b.label })" @click="startRename(b)">
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M12 20h9" /><path d="M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z" />
          </svg>
        </button>
        <button v-if="!servers.viaShell || b.origin === origin" type="button" class="server-action" :title="t('Manage {server}…', { server: b.label })" :aria-label="t('Manage {server}…', { server: b.label })" @click="servers.manage(b)">
          <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="3" />
            <path
              d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 11-2.83 2.83l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 11-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 11-2.83-2.83l.06-.06a1.65 1.65 0 00.33-1.82 1.65 1.65 0 00-1.51-1H3a2 2 0 110-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 112.83-2.83l.06.06a1.65 1.65 0 001.82.33H9a1.65 1.65 0 001-1.51V3a2 2 0 114 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 112.83 2.83l-.06.06a1.65 1.65 0 00-.33 1.82V9a1.65 1.65 0 001.51 1H21a2 2 0 110 4h-.09a1.65 1.65 0 00-1.51 1z"
            />
          </svg>
        </button>
      </template>
    </li>
  </ul>
  <button v-if="!connecting" type="button" class="connect-start" @click="startConnect">{{ t('+ Connect to a server…') }}</button>
  <form v-else class="connect-form" @submit.prevent="servers.goToTyped(address)">
    <input v-model="address" :aria-label="t('Server address')" :placeholder="t('example.com:8420')" autofocus >
    <div class="connect-buttons">
      <button type="submit" class="btn primary small" :disabled="servers.connectPending">{{ t('Go') }}</button>
      <button type="button" class="btn small" @click="connecting = false">{{ t('Cancel') }}</button>
    </div>
  </form>
  <div role="status">
    <p v-if="servers.connectPending" class="hint">{{ t('Connecting…') }}</p>
  </div>
  <p v-if="servers.connectError" class="error" role="alert">{{ servers.connectError }}</p>
</template>

<style scoped src="~/assets/start-sidebar.css"></style>
<style scoped>
.server-dot {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: var(--faint);
}
.server-dot.current {
  background: var(--teal);
}
.server-host {
  display: block;
  font: 11.5px var(--font-mono);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.rename {
  width: 100%;
  font: 500 13.5px var(--font-ui);
  color: var(--text);
  background: var(--surface);
  border: 1px solid var(--line-field);
  border-radius: 6px;
  padding: 7px 8px;
}
</style>
