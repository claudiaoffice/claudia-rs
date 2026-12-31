<script setup lang="ts">
// The documents of the start page (CODE-39): Mine (opened before here, or the collection shown) and the
// documents of the place shown, each row with Details…, its collections and Delete or "take off". Narrowed by the
// search, the tag and the app. Choosing a row only says so: the page around it opens documents.
import { computed, nextTick, ref, type Reactive } from 'vue'
import { vMenuKeys } from '~/lib/menu-keys'
import { labelOf } from '~/lib/document-choice'
import type { Collections } from '~/lib/collections'
import { useI18n } from '~/lib/i18n'
import { entriesOf, keyOf, withoutMissing, type MineEntry } from '~/lib/mine'
import { filterByTag, filterListed, type Listed } from '~/lib/open'
import { ago } from '~/lib/people'
import { hostOf } from '~/lib/server-list'

const props = defineProps<{
  collections: Reactive<Collections>
  /** The documents of the place shown, as its server lists them. */
  documents: Listed[]
  /** Why there is no list, if there is none. */
  listError: string
  /** The server this page is on, and its name in the sidebar. */
  origin: string
  placeLabel: string
  /** While another place is shown, the ids of the documents both have: only these are listed. */
  onBoth: string[] | null
  /** The tags of the place, with how many documents have each. */
  placeTags: Array<{ tag: string; count: number }>
  /** The apps of the server, whether every one is shown, and the one the lists are narrowed to ('' for all). */
  apps: string[]
  isSuite: boolean
  showsAll: boolean
  shownApp: string
  /** The words searched for. */
  query: string
  /** The document chosen, and its app. */
  doc: string
  docApp: string
}>()
const tagFilter = defineModel<string>('tagFilter', { required: true })
const appFilter = defineModel<string>('appFilter', { required: true })
const emit = defineEmits<{
  choose: [id: string, app: string]
  chooseMine: [entry: MineEntry]
  details: [id: string, app: string]
  delete: [document: Listed]
}>()
const { t } = useI18n()
const list = props.collections
/** The name typed for a new collection in a row's menu. */
const menuNewName = ref('')

function newWith(key: string) {
  list.newWith(key, menuNewName.value)
  menuNewName.value = ''
}

const APP_WORDS: Record<string, () => string> = { computes: () => t('Table'), composes: () => t('Text'), creates: () => t('Slides') }

function toggleTag(tag: string) {
  tagFilter.value = tagFilter.value === tag ? '' : tag
}

/** What the list of this place says of a document of Mine: only a document of the place shown can be looked up. */
function detailsOf(entry: MineEntry): { name?: string; description?: string; tags?: string[] } {
  if (entry.origin !== props.origin) return {}
  const listed = props.documents.find((d) => d.id === entry.id && d.app === entry.app)
  return listed ? { name: listed.name, description: listed.description, tags: listed.tags } : {}
}
const mineHere = computed(() => {
  const collection = list.collections.find((c) => c.name === list.shown) ?? { name: '', entries: [] }
  const entries = list.shown === null ? list.mine : entriesOf(collection, list.mine)
  const described = withoutMissing(entries, props.origin, props.documents).map((e) => ({ ...e, ...detailsOf(e) }))
  return filterByTag(filterListed(described, props.query, props.shownApp), tagFilter.value)
})
/** The documents of the place shown. */
const shownDocs = computed(() => props.documents.filter((d) => !props.onBoth || props.onBoth.includes(d.id)))
const placeDocs = computed(() => filterByTag(filterListed(shownDocs.value, props.query, props.shownApp), tagFilter.value))
const placeCount = computed(() => filterListed(shownDocs.value, '', props.shownApp).length)
const searchWords = computed(() => props.query.split(/\s+/).filter(Boolean))

/** What names a listed document of this place in Mine and in collections. */
function placeKey(d: Listed): string {
  return keyOf({ origin: props.origin, app: d.app, id: d.id })
}

async function openMenu(row: string) {
  menuNewName.value = ''
  if (!list.toggleMenu(row)) return
  await nextTick()
  document.querySelector<HTMLElement>('.collection-menu button, .collection-menu input')?.focus()
}
</script>

<template>
  <div class="mine">
    <h2>{{ list.shown === null ? t('Mine · opened before') : t('In {name}', { name: list.shown }) }}</h2>
    <p v-if="!mineHere.length && !listError" class="hint">
      {{ list.shown === null ? t('Nothing opened here yet.') : t('Nothing in this collection yet. Add a document with the bookmark button next to it, or drag it onto the collection.') }}
    </p>
    <ul v-else>
      <li v-for="e in mineHere" :key="keyOf(e)" draggable="true" @dragstart="list.dragStart($event, keyOf(e))">
        <button type="button" class="doc" :title="e.id" :class="{ chosen: e.origin === origin && e.id === doc && e.app === docApp }" @click="emit('chooseMine', e)">
          <AppIcon :size="22" :app="e.app" />
          <span class="name">{{ labelOf(e) }}</span>
          <span class="meta">{{ e.origin === origin ? placeLabel : hostOf(e.origin) }}<template v-if="e.opened"> · {{ ago(e.opened) }}</template></span>
        </button>
        <div class="row-actions">
          <button
            v-if="e.origin === origin"
            type="button"
            class="server-action"
            :title="t('Details of {id}…', { id: labelOf(e) })"
            :aria-label="t('Details of {id}…', { id: labelOf(e) })"
            @click="emit('details', e.id, e.app)"
          >i</button>
          <button
            type="button"
            class="server-action"
            aria-haspopup="menu"
            :aria-expanded="list.menuFor === 'mine ' + keyOf(e)"
            :title="t('Collections of {id}…', { id: labelOf(e) })"
            :aria-label="t('Collections of {id}…', { id: labelOf(e) })"
            @click.stop="openMenu('mine ' + keyOf(e))"
          >
            <svg width="12" height="15" viewBox="0 0 12 15" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M1 1h10v13l-5-4-5 4z" /></svg>
          </button>
          <button
            v-if="list.shown === null"
            type="button"
            class="server-action"
            :title="t('Take {id} off Mine', { id: labelOf(e) })"
            :aria-label="t('Take {id} off Mine', { id: labelOf(e) })"
            @click="list.forget(keyOf(e))"
          >×</button>
          <button
            v-else
            type="button"
            class="server-action"
            :title="t('Take {id} out of {name}', { id: labelOf(e), name: list.shown })"
            :aria-label="t('Take {id} out of {name}', { id: labelOf(e), name: list.shown })"
            @click="list.toggle(list.shown, keyOf(e))"
          >×</button>
        </div>
        <DocDetails v-if="e.origin === origin" :description="e.description" :tags="e.tags" :active="tagFilter" :words="searchWords" :hint="false" @tag="toggleTag" />
        <div v-if="list.menuFor === 'mine ' + keyOf(e)" v-menu-keys class="collection-menu" role="menu" @click.stop @keydown.escape="list.closeMenu">
          <button v-for="c in list.collections" :key="c.name" type="button" role="menuitemcheckbox" :aria-checked="list.isIn(c.name, keyOf(e))" @click="list.toggle(c.name, keyOf(e))">
            <span class="tick" aria-hidden="true">{{ list.isIn(c.name, keyOf(e)) ? '✓' : '' }}</span>{{ c.name }}
          </button>
          <form class="menu-new" @submit.prevent="newWith(keyOf(e))">
            <input v-model="menuNewName" :aria-label="t('New collection')" :placeholder="t('New collection…')" >
          </form>
        </div>
      </li>
    </ul>
  </div>
  <div v-if="list.shown === null" class="list" data-testid="server-documents">
    <div class="list-head">
      <h2>{{ onBoth ? t('On both · {count}', { count: placeCount }) : isSuite ? t('{place} · {count}', { place: placeLabel, count: placeCount }) : t('On this device') }}</h2>
      <div class="filters">
        <select v-if="placeTags.length" v-model="tagFilter" class="filter" data-testid="tag-filter" :aria-label="t('Which tags')">
          <option value="">{{ t('all tags') }}</option>
          <option v-for="c in placeTags" :key="c.tag" :value="c.tag">{{ c.tag }} ({{ c.count }})</option>
        </select>
        <select v-if="showsAll" v-model="appFilter" class="filter" :aria-label="t('Which apps')">
          <option value="">{{ t('all apps') }}</option>
          <option v-for="a in apps" :key="a" :value="a">{{ APP_WORDS[a]?.() ?? a }}</option>
        </select>
      </div>
    </div>
    <p v-if="listError" class="hint">{{ listError }}</p>
    <p v-else-if="onBoth && !placeCount" class="hint">{{ t('You have no document in common yet.') }}</p>
    <p v-else-if="!placeCount" class="hint">{{ t('Nothing yet. Create the first document.') }}</p>
    <ul v-else>
      <li v-for="d in placeDocs" :key="d.app + ' ' + d.id" draggable="true" @dragstart="list.dragStart($event, placeKey(d))">
        <button type="button" class="doc" :title="d.id" :class="{ chosen: d.id === doc && (!docApp || d.app === docApp), plain: !showsAll }" @click="emit('choose', d.id, d.app)">
          <AppIcon v-if="showsAll" :size="22" :app="d.app" />
          <span class="name">{{ labelOf(d) }}</span>
          <span class="meta"><template v-if="showsAll">{{ APP_WORDS[d.app]?.() ?? d.app }} · </template>{{ ago(d.modified) }}<template v-if="d.online">&nbsp;{{ t('· {online} here now', { online: d.online }) }}</template></span>
        </button>
        <div class="row-actions">
          <button
            type="button"
            class="server-action"
            :title="t('Details of {id}…', { id: labelOf(d) })"
            :aria-label="t('Details of {id}…', { id: labelOf(d) })"
            @click="emit('details', d.id, d.app)"
          >i</button>
          <button
            type="button"
            class="server-action"
            aria-haspopup="menu"
            :aria-expanded="list.menuFor === 'place ' + placeKey(d)"
            :title="t('Collections of {id}…', { id: labelOf(d) })"
            :aria-label="t('Collections of {id}…', { id: labelOf(d) })"
            @click.stop="openMenu('place ' + placeKey(d))"
          >
            <svg width="12" height="15" viewBox="0 0 12 15" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M1 1h10v13l-5-4-5 4z" /></svg>
          </button>
          <button
            type="button"
            class="server-action"
            :title="t('Delete {id} from the server…', { id: labelOf(d) })"
            :aria-label="t('Delete {id} from the server…', { id: labelOf(d) })"
            @click="emit('delete', d)"
          >
            <svg width="12" height="14" viewBox="0 0 12 14" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true"><path d="M1 3h10M4.5 3V1.5h3V3M2.5 3l.7 9.5h5.6L9.5 3" /></svg>
          </button>
        </div>
        <DocDetails :description="d.description" :tags="d.tags" :active="tagFilter" :words="searchWords" @tag="toggleTag" />
        <div v-if="list.menuFor === 'place ' + placeKey(d)" v-menu-keys class="collection-menu" role="menu" @click.stop @keydown.escape="list.closeMenu">
          <button v-for="c in list.collections" :key="c.name" type="button" role="menuitemcheckbox" :aria-checked="list.isIn(c.name, placeKey(d))" @click="list.toggle(c.name, placeKey(d))">
            <span class="tick" aria-hidden="true">{{ list.isIn(c.name, placeKey(d)) ? '✓' : '' }}</span>{{ c.name }}
          </button>
          <form class="menu-new" @submit.prevent="newWith(placeKey(d))">
            <input v-model="menuNewName" :aria-label="t('New collection')" :placeholder="t('New collection…')" >
          </form>
        </div>
      </li>
    </ul>
    <p v-if="onBoth" class="hint both">{{ t('Changes reach each other by themselves while both places are online. To send another document, open it and choose File ▸ Manage ▸ Send Document…') }}</p>
  </div>
</template>

<style scoped src="~/assets/start-sidebar.css"></style>
<style scoped>
h2 {
  font: 500 12px/1 var(--font-ui);
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--muted);
  margin: 0 0 10px;
}
.mine ul,
.list ul {
  gap: 6px;
  max-height: 300px;
}
.mine {
  margin-bottom: 18px;
}
.both {
  margin-top: 10px;
}
.mine li,
.list li {
  position: relative;
  flex-wrap: wrap;
  gap: 2px;
}
.name {
  font-weight: 500;
}
.meta {
  color: var(--muted);
  font-size: 12px;
  align-self: center;
}
.doc {
  flex: 1 1 0;
  min-width: 0;
  display: grid;
  /* the name gets the whole width and up to two lines; where and when go underneath */
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  column-gap: 10px;
  row-gap: 1px;
  text-align: left;
  border: 1px solid var(--line-field);
  background: transparent;
  border-radius: 10px;
  padding: 8px 12px;
}
.doc.plain {
  grid-template-columns: minmax(0, 1fr);
}
.doc > :not(.name, .meta) {
  grid-row: span 2;
}
.doc .name {
  overflow: hidden;
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
}
.doc .meta {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.doc:hover,
.doc.chosen {
  border-color: var(--app);
  background: var(--app-soft);
}
.row-actions {
  flex: none;
  display: flex;
  align-items: center;
}
/* in the flow under its row, not floating: the lists scroll, and a floating menu would be cut off by them */
.collection-menu {
  flex: 1 0 100%;
  margin: 2px 0 4px;
  display: grid;
  gap: 2px;
  padding: 6px;
  background: var(--surface);
  border: 1px solid var(--line-field);
  border-radius: 10px;
  box-shadow: var(--shadow);
}
.collection-menu button {
  display: flex;
  gap: 8px;
  padding: 6px 8px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--text);
  text-align: left;
  font: 13px var(--font-ui);
  cursor: pointer;
}
.collection-menu button:hover,
.collection-menu button:focus-visible {
  background: var(--app-soft);
}
.tick {
  width: 14px;
  color: var(--app-text);
}
.menu-new input {
  width: 100%;
  padding: 6px 8px;
  border: 1px solid var(--line-field);
  border-radius: 7px;
  background: var(--surface);
  color: var(--text);
  font: 13px var(--font-ui);
}
.list-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
}
.filters {
  display: flex;
  gap: 8px;
}
.filter {
  font: 12px var(--font-ui);
  color: var(--app-text);
  background: transparent;
  border: none;
}
@media (max-width: 736px) {
  .mine ul,
  .list ul {
    max-height: 300px;
  }
}
</style>
