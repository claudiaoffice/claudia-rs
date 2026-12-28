<script setup lang="ts">
// The start page, and File ▸ Open… over a document (sheet 10): it arranges the places and collections (`PlacesSidebar`),
// what was done (`FrontPageNotices`) and the documents (`DocumentList`) around the form that opens or creates a document
// (`DocumentForm`), and takes a file from the computer (`useFileImport`). It owns the conversation with the shell on the
// start page.
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, watchEffect } from 'vue'
import { appOfAddress, appOfServer, fetchDocsListing, filterListed, startPageAction, tagCounts, type AnySession, type Listed } from '~/lib/open'
import { useCollections } from '~/lib/collections'
import { useDocumentForm } from '~/lib/document-form'
import { useFileImport } from '~/lib/file-import'
import { useListedDocumentChanges } from '~/lib/listed-document-changes'
import { useServerList } from '~/lib/server-list'
import { keepRefreshing } from '~/lib/listing-refresh'
import { keyOf, type MineEntry } from '~/lib/mine'
import { holdPresence } from '~/lib/presence'
import { defaultLabel } from '~/lib/server-bookmarks'
import { createShellBridge, detectHandler, detectParentSink, isApp, type ShellBridge } from '~/lib/shell-bridge'
import { LANGUAGES, useI18n } from '~/lib/i18n'
import { useTheme } from '~/lib/theme'
import type { AdminStatus } from '~/lib/admin-api'
import { rememberedText } from '~/lib/storage'
import DocumentForm from '~/components/start/DocumentForm.vue'
import Modal from '~/components/ui/Modal.vue'
import { useSeveralFiles } from '~/lib/several-files'
import { placeWords, useThisDevice } from '~/lib/this-device'

const { t, locale, choose: chooseLanguage } = useI18n()
const { dark, toggle: toggleDark } = useTheme()

const props = defineProps<{
  /** File ▸ New (D123): land with the document field blank and focused, instead of the one just closed. */
  startFresh?: boolean
  /** A document to begin with, by its id, as one that has just come from another device. */
  choose?: string
  /** File ▸ Open… (sheet 10, B1): shown in a dialog over a document, which it replaces once another is open. */
  modal?: boolean
  /** File ▸ Open a File…: ask for a file at once. */
  pickFile?: boolean
  /** In the dialog: the document's own conversation with the shell. The dialog borrows it (the shell's server list,
   * the window's app); a second bridge would take the shell's messages away from the document for good. */
  /** Inside a document of a claudia device: what is opened here is on the device too. */
  onDevice?: boolean
  shellBridge?: (ShellBridge & { detach: () => void }) | null
}>()
const emit = defineEmits<{ opened: [session: AnySession]; close: [] }>()

// `server` is a bare host (`host` or `host:port`, as `location.host` gives it); it starts from `?server=` (a dev-only
// escape hatch for pointing this page at a different backend) and otherwise this page's own host. Switching to another
// server is never an in-page change of this ref (`useServerList`).
const server = ref(new URLSearchParams(location.search).get('server') ?? location.host)
const origin = computed(() => `${location.protocol}//${server.value}`)
const { told } = useThisDevice()
const shell = ref<(ShellBridge & { detach: () => void }) | null>(null)
const inShell = (detectHandler() ?? detectParentSink()) !== null // a native shell: WebKit's handler, or a Neutralino parent
/** The app of the desktop window this page is in (D444): its documents only, its files only. `null` in a browser tab. */
const windowApp = computed(() => shell.value?.windowApp ?? null)

const navigate = (url: string) => {
  location.href = url
}
const servers = reactive(useServerList({ origin, shell, inShell, navigate }))
const collections = reactive(useCollections({ windowApp }))
const imports = reactive(useFileImport({ origin, windowApp }))
const several = reactive(useSeveralFiles({ origin, open: () => form.go('open') }))

/** This place, as the person calls it: the device's name, once it said it. */
const placeLabel = computed(() => told.value?.device.name || servers.placeLabel)

/** The other place whose documents are shown (mock 5 of E18.14, board B), by its id; `null` for this one. */
const shownPlaceId = ref<string | null>(null)
const shownPlace = computed(() => told.value?.places.find((place) => place.id === shownPlaceId.value) ?? null)
/** The heading and the search say which place is shown. */
const shownLabel = computed(() => shownPlace.value?.name ?? placeLabel.value)
// Removed: this one is shown. Not while the device is gone for a moment, and tells of none.
watch(shownPlace, (place) => {
  if (!place && told.value) shownPlaceId.value = null
})
function showPlace(id: string | null) {
  shownPlaceId.value = id
  collections.shown = null
}
watch(
  () => collections.shown,
  (collection) => {
    if (collection !== null) shownPlaceId.value = null
  },
)

const documents = ref<Listed[]>([])
/** What an older version of claudia made, which nobody can open: said to who types its name. */
const madeByOlderVersion = ref<string[]>([])
const listError = ref('')
/** The first look at the server (its apps among it): Create waits for it, so that a person — or a script — quick
 * enough to press Create before the list is there is not asked for a kind on a server of one app. */
let listed: Promise<void> = Promise.resolve()
const signingIn = useDocumentForm({
  server,
  origin,
  windowApp,
  documents,
  madeByOlderVersion,
  listed: () => listed,
  // The dialog inside a protocol 3 document stays on that document's server (Taiga #1048).
  onDevice: () => !props.modal || !!props.onDevice,
  asksWhichFile: (id, name) => several.asks(id, name),
  keepOpened: (app, id) => { collections.remember({ origin: origin.value, app, id }); },
  opened: (session) => { emit('opened', session); },
})
const form = reactive(signingIn)
const formView = ref<InstanceType<typeof DocumentForm> | null>(null)
const notice = ref('')
const changes = reactive(useListedDocumentChanges({
  server,
  documents,
  user: signingIn.user,
  notice,
  forget: (app, id) => { collections.forget(keyOf({ origin: origin.value, app, id })); },
}))
/** What `/api/docs` said this server serves, before any document has been opened or even made. */
const serverApp = ref('')
/** The apps this server hosts (D430): one for a server of one app, three for the one server of the suite. */
const apps = ref<string[]>([])
const isSuite = computed(() => apps.value.length > 1)
const query = ref('')
const appFilter = ref(appOfAddress(location.search))
const searchField = ref<HTMLInputElement | null>(null)
const fileInput = ref<HTMLInputElement | null>(null)
/** Every app with the filter (a browser tab on a server of several apps), or one app. */
const showsAll = computed(() => isSuite.value && !windowApp.value)
/** The app the lists are narrowed to: the window's, else the filter's ('' for all). */
const shownApp = computed(() => windowApp.value ?? appFilter.value)
/** The server serves one app and says so; a listed document is the fallback (see `appOfServer`). */
const app = computed(() =>
  windowApp.value ??
  (isSuite.value ? form.docApp || appFilter.value || 'claudia' : appOfServer({ app: serverApp.value, documents: documents.value }, appOfAddress(location.search))),
)
/** The tag the lists are narrowed to ('' for all): a chip sets it, choosing it again or "all tags" clears it. */
const tagFilter = ref('')
/** The tags used on this place, for the filter and to offer while typing (of the app shown, if one is). */
const placeTags = computed(() => tagCounts(filterListed(documents.value, '', shownApp.value)))
watch(placeTags, (tags) => {
  if (tagFilter.value && !tags.some((c) => c.tag === tagFilter.value)) tagFilter.value = ''
})

const words = computed(
  () =>
    ({
      composes: {
        headline: t('Write together.'),
        sub: t('Open a text, or start a new one. Everybody you invite writes in the same text, and so does the ai: it proposes, you decide.'),
      },
      creates: {
        headline: t('Say it on a slide.'),
        sub: t('Open a presentation, or start a new one. Everybody you invite works on the same slides at the same time.'),
      },
    })[app.value] ?? {
      headline: t('Think with your data.'),
      sub: t('Open a table, or start a new one. Everybody you invite works in the same table, and so does the ai.'),
    },
)
watchEffect(() => {
  document.documentElement.dataset.app = app.value
})

/**
 * What a server says about itself, on landing here or on a fresh mount at a different one (E3.11): its document
 * list, plus the earliest administrator's name if it has one — enough to bookmark it with a sensible label without
 * making anybody open a document first. Both are plain absolute fetches, so pointing this page at another server with
 * `?server=` in dev keeps working.
 */
async function loadServer() {
  listError.value = ''
  const listing = await fetchDocsListing(origin.value)
  if ('error' in listing) listError.value = listing.error
  else {
    documents.value = listing.documents
    madeByOlderVersion.value = listing.madeByOlderVersion
    // The address and the last visit name a document by its id: the field says what it is called.
    const named = listing.documents.find((d) => d.id === form.doc.trim())
    if (named) form.choose(named.id, named.app)
    apps.value = listing.apps
    if (apps.value.length === 1) form.newApp = apps.value[0] ?? ''
    else if (!apps.value.includes(form.newApp) && !windowApp.value) form.newApp = '' // the address names an app this server does not host
    // The server says which app it serves, and has done all along; this page used to read only the documents and
    // guess the app from the first of them, so a server with none looked like computes whatever it was serving.
    serverApp.value = listing.app
  }
  let status: Pick<AdminStatus, 'administrator' | 'name'> = { administrator: null, name: null }
  try {
    const answer = await fetch(`${origin.value}/api/admin/status`)
    if (answer.ok) {
      const said = await answer.json()
      status = { administrator: said.administrator ?? null, name: said.name ?? null }
    }
  } catch {
    /* no hint this time — the bare host still makes a fine default label, and it's refreshed on the next visit */
  }
  servers.offerLabel(defaultLabel(origin.value, status))
}

/** The list alone, asked for again while the page is shown; one that cannot be read leaves the list as it is. */
async function refreshList() {
  const [from, before] = [origin.value, documents.value]
  const listing = await fetchDocsListing(from)
  // Nor one that was changed here meanwhile, as by deleting a document or choosing another server: it is older than that.
  if ('error' in listing || origin.value !== from || documents.value !== before) return
  listError.value = ''
  madeByOlderVersion.value = listing.madeByOlderVersion
  // Only a list that changed, so that nothing the person is about to press is drawn anew.
  if (JSON.stringify(listing.documents) !== JSON.stringify(documents.value)) documents.value = listing.documents
}

/** Say hello to the shell, if there is one (not before this page knows which app its server runs, when it can). */
const shellRemovers: Array<() => void> = []

/** The native menu's entries on the front page (sheet 11): File ▸ New, Open…, Open a File…, View ▸ Dark Mode,
 * Preferences ▸ App Language and Help ▸ About. The shell shows no others here. Each does something the person sees
 * (D503): before, Open… and New only moved the focus, which a window whose page did not have the focus did not show at
 * all. */
function onShellAction(action: string, target?: string) {
  const todo = startPageAction(action, target)
  if (todo === null) return
  if (todo.kind === 'choose-file') chooseFile()
  else if (todo.kind === 'find-document') findDocument()
  else if (todo.kind === 'new-document') startNew()
  else if (todo.kind === 'dark') {
    if (todo.on === undefined || todo.on !== dark()) toggleDark()
  } else if (todo.kind === 'language') void chooseLanguage(todo.tag)
  else aboutOpen.value = true
}

/** Help ▸ About, asked for by the native menu: the Windows and macOS clients have no About dialog of their own (CODE-94). */
const aboutOpen = ref(false)

/** The ticks of Dark Mode and the language, for the shell's menu (only while this page owns the bridge). */
watchEffect(() => {
  const bridge = shell.value
  if (!bridge?.ready || props.modal) return
  bridge.reportStates({
    'view.dark': { checked: dark() },
    ...Object.fromEntries(LANGUAGES.map(([tag]) => [`config.language.${tag}`, { checked: locale.value === tag }])),
  })
})
function attachShell() {
  if (!inShell) return
  if (props.modal) {
    const borrowed = props.shellBridge
    if (!borrowed) return
    shell.value = borrowed
    shellRemovers.push(borrowed.onConnectFailed((_code, message) => servers.connectFailed(message)))
    return
  }
  const bridge = createShellBridge(isApp(app.value) ? app.value : undefined, undefined, (b) => reactive(b) as typeof b, 'start')
  bridge.onAction(onShellAction)
  // A file dropped on the window that the web view keeps from the page comes from the shell instead (D505: WebKitGTK).
  bridge.onFileOffered((file) => takeFile(file))
  bridge.onFileOfferFailed((name, why) => {
    imports.refusal = why === 'too-large' ? t('{name} is too large to be dropped here.', { name }) : t('{name} did not arrive whole. Drop it again.', { name })
  })
  bridge.onConnectFailed((_code, message) => servers.connectFailed(message))
  shell.value = bridge
}

watch(windowApp, (own) => {
  if (own) form.newApp = own
})
onBeforeUnmount(() => {
  for (const remove of shellRemovers.splice(0)) remove()
  if (!props.modal) shell.value?.detach() // a borrowed bridge stays the document's
})

/** Ctrl+F searches, Ctrl+Shift+O opens a file (sheet 10, D); Escape leaves the collection shown (the dialog of
 * File ▸ Open has its own Escape, which closes it). */
function onKey(event: KeyboardEvent) {
  if (event.key === 'Escape' && !props.modal && collections.shown !== null && collections.menuFor === null && !typingIn(event.target)) {
    collections.shown = null
    return
  }
  const mod = event.ctrlKey || event.metaKey
  if (!mod || event.altKey) return
  if (event.shiftKey && event.key.toLowerCase() === 'o') {
    event.preventDefault()
    chooseFile()
  } else if (!event.shiftKey && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    searchField.value?.focus()
  }
}
/** Is the key going to a field (where Escape belongs to the field)? */
function typingIn(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName))
}
onMounted(() => window.addEventListener('keydown', onKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
onMounted(() => window.addEventListener('click', collections.closeMenu))
onBeforeUnmount(() => window.removeEventListener('click', collections.closeMenu))

/** The front page holds the presence socket while it is shown (D434, D445): it has no document's connection, and a
 * desktop server stops once nothing is connected. In File ▸ Open the document's own connection does that. */
let releasePresence: (() => void) | null = null
onMounted(() => {
  if (!props.modal) releasePresence = holdPresence(origin.value)
})
onBeforeUnmount(() => releasePresence?.())

let stopRefreshing: (() => void) | null = null
let left = false
onBeforeUnmount(() => {
  left = true
  stopRefreshing?.()
})

onMounted(async () => {
  if (props.pickFile) chooseFile()
  form.user = rememberedText('claudia.user')
  if (props.choose) form.doc = props.choose
  if (!form.doc && !props.startFresh) form.doc = rememberedText('claudia.doc')
  if (props.startFresh) formView.value?.focusDocument()
  listed = loadServer()
  await listed
  if (!left) stopRefreshing = keepRefreshing(refreshList)
  attachShell()
  servers.settle()
})

/** A document from Mine: here, it is chosen; on another place, that place's page opens with it chosen. */
function chooseMine(entry: MineEntry) {
  if (entry.origin === origin.value) return form.choose(entry.id, entry.app)
  servers.openOn(entry.origin, `${entry.origin}/?app=${encodeURIComponent(entry.app)}&doc=${encodeURIComponent(entry.id)}`)
}

/** "Open…" of a document that has just come from another device: it is chosen, for name and password. */
async function openArrived(id: string, app: string) {
  collections.shown = null
  await loadServer()
  form.choose(id, app)
  formView.value?.focusDocument()
}

/** Open a File… (sheet 10, B2). */
function chooseFile() {
  imports.choose(fileInput.value)
}

function takeFile(file: File | undefined) {
  notice.value = ''
  void imports.take(file)
}

/** The page has the focus of its window (a desktop window's menu leaves it with the window, not with the page). */
function focusPage() {
  window.focus()
}

/** File ▸ Open… on the front page (D503): the list is where documents are opened from, so the search field over it
 * gets the focus, its text selected, and comes into view. */
function findDocument() {
  focusPage()
  const field = searchField.value
  if (!field) return
  field.scrollIntoView({ block: 'nearest' })
  field.focus()
  field.select()
}

/** File ▸ New on the front page (D503): a new document starts with its name, so the Document field is emptied and gets
 * the focus, and the "start a new one" part of the form is marked until something else is done. */
function startNew() {
  focusPage()
  form.error = ''
  form.doc = ''
  form.startingNew = true
  void nextTick(() => formView.value?.showStartNew())
}

/** An Office or OpenDocument file becomes a new document (D438): the usual create, with the upload. */
async function importFile(values: { id: string; user: string; password: string; keep: boolean; description: string; tags: string[] }) {
  await imports.importAs(async (file, onAnswered) => {
    form.doc = values.id
    form.user = values.user
    form.password = values.password
    form.newApp = file.app
    await form.go('create', { upload: file.upload, keep: values.keep, description: values.description, tags: values.tags }, onAnswered)
    return form.error
  })
}

/** A Claudia file goes in as it is (D442), then is opened with its own name and password. */
async function placeFile() {
  form.busy = true
  const placed = await imports.placeIncoming()
  form.busy = false
  if (!placed) return
  await loadServer()
  form.choose(placed.id, placed.app)
  notice.value = t('{id} is here now. Open it with your name and password in it.', { id: placed.id })
}

function openExisting() {
  const here = imports.existing()
  if (here) form.choose(here.id, here.app)
}

</script>

<template>
  <component
    :is="modal ? Modal : 'main'"
    v-bind="modal ? { title: t('Open'), width: 1080 } : { class: 'open' }"
    :class="{ dragging: imports.dragging }"
    @close="emit('close')"
    @dragover.prevent="imports.dragOver"
    @dragleave.self="imports.dragging = false"
    @drop.prevent="imports.dropped"
  >
    <header v-if="!modal">
      <Wordmark />
      <span v-if="!isSuite" class="tag"><AppIcon :size="20" :app="app" /> {{ app }}</span>
    </header>
    <section class="card" :class="{ inside: modal }">
      <PlacesSidebar :shown="shownPlaceId" :collections="collections" @show="showPlace" />

      <div class="main">
        <FrontPageNotices :refusal="imports.refusal" :notice="notice" @open="openArrived" />
        <button v-if="collections.shown !== null" type="button" class="back link" data-testid="all-documents" @click="collections.shown = null">← {{ t('All documents') }}</button>
        <h1>{{ collections.shown ?? (shownPlace || showsAll ? shownLabel : words.headline) }}</h1>
        <p v-if="shownPlace" class="sub place" data-testid="shown-place">
          {{ placeWords(shownPlace) }}<template v-if="shownPlace.address"> · {{ shownPlace.address }}</template>
        </p>
        <p v-else class="sub">
          {{ collections.shown !== null ? t('The documents you put into this collection, on any place.') : showsAll ? t('Tables, texts and slides on this place, and the documents you opened before.') : words.sub }}
        </p>

        <div class="tools">
          <label class="search">
            <span class="sr-only">{{ t('Search') }}</span>
            <input ref="searchField" v-model="query" type="search" name="search" :placeholder="t('Search Mine and {place}', { place: shownLabel })" >
            <kbd>Ctrl+F</kbd>
          </label>
          <button class="btn" type="button" :disabled="form.busy" @click="chooseFile">{{ t('Open a File…') }}</button>
          <input ref="fileInput" class="sr-only" type="file" :accept="imports.accept" tabindex="-1" aria-hidden="true" @change="imports.picked" >
        </div>
        <p class="hint drop">{{ imports.takes }}</p>

        <div class="cols">
          <div>
            <DocumentList
              v-model:tag-filter="tagFilter"
              v-model:app-filter="appFilter"
              :collections="collections"
              :documents="documents"
              :list-error="listError"
              :origin="origin"
              :place-label="placeLabel"
              :on-both="shownPlace?.documents ?? null"
              :place-tags="placeTags"
              :apps="apps"
              :is-suite="isSuite"
              :shows-all="showsAll"
              :shown-app="shownApp"
              :query="query"
              :doc="form.meantId"
              :doc-app="form.docApp"
              @choose="form.choose"
              @choose-mine="chooseMine"
              @details="changes.editDetails"
              @delete="changes.askDelete"
            />
          </div>

          <DocumentForm ref="formView" :document-form="form" :collections="collections" :origin="origin" :apps="apps" :shows-all="showsAll" />
        </div>
      </div>
    </section>
    <NewPresentationDialog
      v-if="form.templateChoice"
      :templates="form.templateChoice"
      :busy="form.busy"
      :error="form.templateError"
      @create="form.createFromTemplate"
      @close="form.templateChoice = null"
    />
    <SeveralFilesDialog v-if="several.question" v-bind="several.question" :busy="several.busy" :error="several.error" @close="several.cancel" @open="several.goOn" />
    <RecoveryKeyDialog v-if="form.fresh" :recovery-key="form.fresh.key" :doc="form.doc.trim()" @done="form.proceed" />
    <DeleteFromListDialog v-if="changes.deleting" :id="changes.deleting.id" :user="form.user" :busy="changes.deleteBusy" :error="changes.deleteError" @close="changes.deleting = null" @delete="changes.deleteListed" />
    <DetailsDialog
      v-if="changes.editing"
      :id="changes.editing.id"
      :description="changes.editing.description"
      :tags="changes.editing.tags"
      :user="form.user"
      :place="placeLabel"
      :counts="placeTags"
      :busy="changes.detailsBusy"
      :error="changes.detailsError"
      @close="changes.editing = null"
      @save="changes.saveEditing"
    />
    <ImportDialog
      v-if="imports.incoming"
      :file="imports.incoming"
      :place="placeLabel"
      :user="form.user"
      :busy="form.busy"
      :error="imports.error"
      :phase="imports.phase"
      :sent="imports.sent"
      :counts="placeTags"
      @close="imports.cancel"
      @import="importFile"
      @place="placeFile"
      @existing="openExisting"
    />
  <AboutDialog v-if="aboutOpen && windowApp" :app="windowApp" @close="aboutOpen = false" />
  </component>
</template>

<style scoped>
.open {
  height: 100%;
  display: grid;
  grid-template-rows: auto 1fr;
  background: linear-gradient(160deg, var(--paper) 55%, var(--mist));
  overflow: auto;
}
header {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 6px 28px; /* the front page is long: the card starts close under the wordmark (owner, 2026-11-14) */
}
.tag {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-weight: 500;
}
.card {
  align-self: start;
  justify-self: center;
  width: min(1000px, calc(100% - 32px));
  margin-top: 0;
  display: flex;
  align-items: stretch;
  background: var(--surface);
  border-radius: 18px;
  box-shadow: var(--shadow);
  overflow: hidden;
}
.main {
  flex: 1 1 auto;
  min-width: 0;
  padding: 36px 40px 32px;
}
/* the way out of a collection: first thing in the main part, so it is found before the list is */
.back {
  display: inline-block;
  margin: 0 0 10px;
  font-size: 13.5px;
}
h1 {
  font: 400 40px/1.1 var(--font-display);
  margin: 0 0 8px;
}
.sub {
  margin: 0 0 24px;
  color: var(--muted);
  max-width: 52ch;
}
/* a state, as in the list, but at the start of a line */
.sub.place::first-letter {
  text-transform: uppercase;
}
.cols {
  display: grid;
  /* minmax(0, …): a long document name must not push the form out of the card */
  grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
  gap: 32px;
}
.card {
  margin-bottom: 4vh;
}
.hint {
  color: var(--muted);
  font-size: 12px;
  margin: 0;
}
.link {
  border: 0;
  padding: 0;
  background: none;
  color: var(--app-text); /* --app as literal text fails contrast in dark mode — the owner's 2026-11-06 report */
  font: inherit;
  text-decoration: underline;
  cursor: pointer;
}
.card.inside {
  width: 100%;
  margin: 0;
  box-shadow: none;
  border: 1px solid var(--line);
}
.dragging .card {
  outline: 2px dashed var(--app);
  outline-offset: 4px;
}
.tools {
  display: flex;
  gap: 12px;
  align-items: center;
}
.search {
  flex: 1;
  position: relative;
  display: flex;
}
.search input {
  flex: 1;
  padding: 9px 64px 9px 12px;
  border: 1px solid var(--line-field);
  border-radius: 9px;
  background: var(--surface);
  color: var(--text);
  font: 13.5px var(--font-ui);
}
.search kbd {
  position: absolute;
  right: 10px;
  top: 50%;
  transform: translateY(-50%);
  font: 11px var(--font-mono);
  color: var(--muted);
}
.drop {
  margin: 6px 0 18px;
  text-align: right;
}
@media (max-width: 736px) {
  .cols {
    grid-template-columns: 1fr;
  }
  .card {
    flex-direction: column;
  }
  .main {
    padding: 24px 20px;
  }
}
</style>
