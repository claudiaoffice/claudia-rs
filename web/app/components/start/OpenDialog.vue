<script setup lang="ts">
// The start page, and File ▸ Open… over a document (sheet 10): it arranges the places (`ServerList`), the collections
// (`CollectionList`) and the documents (`DocumentList`) around the form that opens or creates a document, and takes
// a file from the computer (`useFileImport`). It owns the conversation with the shell on the start page.
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch, watchEffect } from 'vue'
import { Link, socketUrl } from '~/lib/protocol'
import { appOfAddress, appOfServer, fetchDocsListing, filterListed, openSession, saveDetails, deleteFromServer, startPageAction, tagCounts, type AnySession, type Listed, type ServerSession } from '~/lib/open'
import { useCollections } from '~/lib/collections'
import { useFileImport } from '~/lib/file-import'
import { useServerList } from '~/lib/server-list'
import { documentToOpen, labelOf } from '~/lib/document-choice'
import { keepRefreshing } from '~/lib/listing-refresh'
import { keyOf, type MineEntry } from '~/lib/mine'
import { holdPresence } from '~/lib/presence'
import { currentLocale } from '~/lib/locale'
import { fetchTemplates, needsChoice, startFromTemplate, type TemplateCard } from '~/lib/templates'
import { defaultLabel } from '~/lib/server-bookmarks'
import { createShellBridge, detectHandler, detectParentSink, isApp, type ShellBridge } from '~/lib/shell-bridge'
import { LANGUAGES, useI18n } from '~/lib/i18n'
import { useLoginWait } from '~/lib/login-wait'
import { useTheme } from '~/lib/theme'
import type { AdminStatus } from '~/lib/admin-api'
import { remember, rememberedText } from '~/lib/storage'
import Modal from '~/components/ui/Modal.vue'
import { openOnDevice } from '~/lib/protocol-4/opening'
import { useSeveralFiles } from '~/lib/several-files'

const { t, locale, choose: chooseLanguage } = useI18n()
const { dark, toggle: toggleDark } = useTheme()

const props = defineProps<{
  /** File ▸ New (D123): land with the document field blank and focused, instead of the one just closed. */
  startFresh?: boolean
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
const shell = ref<(ShellBridge & { detach: () => void }) | null>(null)
const inShell = (detectHandler() ?? detectParentSink()) !== null // a native shell: WebKit's handler, or a Neutralino parent
/** The app of the desktop window this page is in (D444): its documents only, its files only. `null` in a browser tab. */
const windowApp = computed(() => shell.value?.windowApp ?? null)

const navigate = (url: string) => {
  location.href = url
}
const servers = reactive(useServerList({ origin, shell, inShell, protocol: location.protocol, navigate }))
const collections = reactive(useCollections({ windowApp }))
const imports = reactive(useFileImport({ origin, windowApp }))
const several = reactive(useSeveralFiles({ origin, open: () => go('open') }))

const documents = ref<Listed[]>([])
const listError = ref('')
const doc = ref(new URLSearchParams(location.search).get('doc') ?? '')
/** The id of the document chosen from a list, while the field says what it is called; '' for a name typed by hand. */
const chosen = ref('')
const docField = ref<HTMLInputElement | null>(null)
const user = ref('')
const password = ref('')
const error = ref('')
const wait = useLoginWait() // failed logins make the next one wait (D1266)
const busy = ref(false)
/** The recovery key of a document that was just made, shown before the person goes in (the session waits here). */
const fresh = shallowRef<{ session: ServerSession; key: string; announce: boolean } | null>(null)
/** "I forgot my password": the form that comes in with the recovery key. */
const recovering = ref(false)
const recoveryKey = ref('')
/** What `/api/docs` said this server serves, before any document has been opened or even made. */
const serverApp = ref('')
/** The apps this server hosts (D430): one for a server of one app, three for the one server of the suite. */
const apps = ref<string[]>([])
const isSuite = computed(() => apps.value.length > 1)
/** The app of the document chosen from a list (its address names the app, D431); '' for a name typed by hand. */
const docApp = ref('')
/** The kind of a new document: asked every time on a server of several apps (sheet 10), unless the address names an app (D1681). */
const newApp = ref(appOfAddress(location.search))
const query = ref('')
const appFilter = ref(appOfAddress(location.search))
const searchField = ref<HTMLInputElement | null>(null)
const fileInput = ref<HTMLInputElement | null>(null)
/** The first control of "Or start a new one", for File ▸ New in the native menu. */
const newStart = ref<HTMLButtonElement | null>(null)
const notice = ref('')
const APP_WORDS: Record<string, () => string> = { computes: () => t('Table'), composes: () => t('Text'), creates: () => t('Slides') }
/** Every app with the filter (a browser tab on a server of several apps), or one app. */
const showsAll = computed(() => isSuite.value && !windowApp.value)
/** The app the lists are narrowed to: the window's, else the filter's ('' for all). */
const shownApp = computed(() => windowApp.value ?? appFilter.value)
/** The server serves one app and says so; a listed document is the fallback (see `appOfServer`). */
const app = computed(() =>
  windowApp.value ??
  (isSuite.value ? docApp.value || appFilter.value || 'claudia' : appOfServer({ app: serverApp.value, documents: documents.value }, appOfAddress(location.search))),
)
/** The tag the lists are narrowed to ('' for all): a chip sets it, choosing it again or "all tags" clears it. */
const tagFilter = ref('')
/** The tags used on this place, for the filter and to offer while typing (of the app shown, if one is). */
const placeTags = computed(() => tagCounts(filterListed(documents.value, '', shownApp.value)))
watch(placeTags, (tags) => {
  if (tagFilter.value && !tags.some((c) => c.tag === tagFilter.value)) tagFilter.value = ''
})

// Details… of a document (sheet 10): its description and tags, changed from the list without opening it.
const editing = ref<{ id: string; app: string; description: string; tags: string[] } | null>(null)
const detailsError = ref('')
const detailsBusy = ref(false)
/** A connection to a document of the list that is not open, as the person who confirms something about it. */
function linkTo(target: { id: string; app: string }, as: { user: string; password: string }): () => Link {
  return () =>
    new Link({
      url: socketUrl(target.id, { protocol: location.protocol, host: server.value }, target.app || undefined),
      user: as.user,
      password: as.password,
      locale: currentLocale(),
    })
}
function editDetails(id: string, app: string) {
  const listed = documents.value.find((d) => d.id === id && d.app === app)
  detailsError.value = ''
  editing.value = { id, app, description: listed?.description ?? '', tags: [...(listed?.tags ?? [])] }
}
async function saveEditing(values: { user: string; password: string; description: string; tags: string[] }) {
  const target = editing.value
  if (!target) return
  detailsBusy.value = true
  detailsError.value = ''
  const saved = await saveDetails(linkTo(target, values), values.password, values.description, values.tags)
  detailsBusy.value = false
  if ('error' in saved) {
    detailsError.value = saved.error
    return
  }
  user.value = values.user
  documents.value = documents.value.map((d) => (d.id === target.id && d.app === target.app ? { ...d, ...saved } : d))
  editing.value = null
  notice.value = t('The description and tags of {id} are saved.', { id: target.id })
}
/** The document whose Delete was pressed in the list on this server (D1608), and how deleting it goes. */
const deleting = ref<{ id: string; app: string } | null>(null)
const deleteError = ref('')
const deleteBusy = ref(false)
function askDelete(d: Listed) {
  deleteError.value = ''
  deleting.value = { id: d.id, app: d.app }
}
async function deleteListed(values: { user: string; password: string }) {
  const target = deleting.value
  if (!target) return
  deleteBusy.value = true
  deleteError.value = ''
  const done = await deleteFromServer(linkTo(target, values), values.password)
  deleteBusy.value = false
  if ('error' in done) {
    deleteError.value = done.error
    return
  }
  user.value = values.user
  documents.value = documents.value.filter((d) => !(d.id === target.id && d.app === target.app))
  collections.forget(keyOf({ origin: origin.value, app: target.app, id: target.id }))
  deleting.value = null
  notice.value = t('{id} is deleted from the server.', { id: target.id })
}
/** The document the field means, or why it means none; its id, '' when it means none. */
const meant = computed(() => documentToOpen(doc.value, chosen.value, documents.value))
const meantId = computed(() => ('id' in meant.value ? meant.value.id : ''))
const chosenKey = computed(() => keyOf({ origin: origin.value, app: docApp.value, id: meantId.value }))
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
/** The first look at the server (its apps among it): Create waits for it, so that a person — or a script — quick
 * enough to press Create before the list is there is not asked for a kind on a server of one app. */
let listed: Promise<void> = Promise.resolve()
async function loadServer() {
  listError.value = ''
  const listing = await fetchDocsListing(origin.value)
  if ('error' in listing) listError.value = listing.error
  else {
    documents.value = listing.documents
    // The address and the last visit name a document by its id: the field says what it is called.
    const named = listing.documents.find((d) => d.id === doc.value.trim())
    if (named) choose(named.id, named.app)
    apps.value = listing.apps
    if (apps.value.length === 1) newApp.value = apps.value[0] ?? ''
    else if (!apps.value.includes(newApp.value) && !windowApp.value) newApp.value = '' // the address names an app this server does not host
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
  if (own) newApp.value = own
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
  user.value = rememberedText('claudia.user')
  if (!doc.value && !props.startFresh) doc.value = rememberedText('claudia.doc')
  if (props.startFresh) docField.value?.focus()
  listed = loadServer()
  await listed
  if (!left) stopRefreshing = keepRefreshing(refreshList)
  attachShell()
  servers.settle()
})

/** Show the session at last. (What a new document starts with — a table's first sheet, a text's language — the server
 * made when it created it, as nobody's undo step: UX-33.) */
async function enter(session: ServerSession, announce = true) {
  remember('claudia.user', user.value.trim())
  remember('claudia.doc', doc.value.trim())
  collections.remember({ origin: origin.value, app: session.state.app, id: session.state.doc || doc.value.trim() })
  const imported = announce ? session.imported : undefined // a presentation from a template is no file anyone gave
  if (imported) {
    const hidden = imported.losses.reduce((sum, loss) => sum + loss.count, 0)
    session.notice(
      imported.kept
        ? hidden === 1
          ? t('{name} is here. One thing it holds is not shown, and stays in the kept file.', { name: imported.name })
          : hidden
            ? t('{name} is here. {count} things it holds are not shown, and stay in the kept file.', { name: imported.name, count: hidden })
            : t('{name} is here, and kept inside the document for Download.', { name: imported.name })
        : t('{name} is here. The file was not kept: Download writes a new one.', { name: imported.name }),
    )
  }
  emit('opened', session)
}

/** A document from a list: its id, whose name the field shows, and its app (the address names it, D431). */
function choose(id: string, docAppName: string) {
  const listing = documents.value.find((d) => d.id === id && d.app === docAppName)
  doc.value = listing ? labelOf(listing) : id
  chosen.value = id
  docApp.value = docAppName
  startingNew.value = false
}

/** A document from Mine: here, it is chosen; on another place, that place's page opens with it chosen. */
function chooseMine(entry: MineEntry) {
  if (entry.origin === origin.value) return choose(entry.id, entry.app)
  servers.openOn(entry.origin, `${entry.origin}/?app=${encodeURIComponent(entry.app)}&doc=${encodeURIComponent(entry.id)}`)
}

// A name typed by hand belongs to whichever app has a document of that name here (the old address then decides); in
// a desktop window it is always a document of the window's app (D444).
watch(doc, () => {
  const own = windowApp.value
  const id = meantId.value
  if (id !== chosen.value) chosen.value = ''
  const named = documents.value.filter((d) => d.id === id && (!own || d.app === own))
  if (!named.some((d) => d.app === docApp.value)) docApp.value = named.length === 1 ? (named[0]?.app ?? '') : (own ?? '')
})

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
const startingNew = ref(false)
function startNew() {
  focusPage()
  error.value = ''
  doc.value = ''
  startingNew.value = true
  void nextTick(() => {
    newStart.value?.scrollIntoView({ block: 'nearest' })
    docField.value?.focus()
  })
}

/** An Office or OpenDocument file becomes a new document (D438): the usual create, with the upload. */
async function importFile(values: { id: string; user: string; password: string; keep: boolean; description: string; tags: string[] }) {
  await imports.importAs(async (file, onAnswered) => {
    doc.value = values.id
    user.value = values.user
    password.value = values.password
    newApp.value = file.app
    await go('create', { upload: file.upload, keep: values.keep, description: values.description, tags: values.tags }, onAnswered)
    return error.value
  })
}

/** A Claudia file goes in as it is (D442), then is opened with its own name and password. */
async function placeFile() {
  busy.value = true
  const placed = await imports.placeIncoming()
  busy.value = false
  if (!placed) return
  await loadServer()
  choose(placed.id, placed.app)
  notice.value = t('{id} is here now. Open it with your name and password in it.', { id: placed.id })
}

function openExisting() {
  const here = imports.existing()
  if (here) choose(here.id, here.app)
}

/** The templates of New presentation while it is asked which one (E10.22, D1538); `null` while it is not. */
const templateChoice = ref<TemplateCard[] | null>(null)
const templateError = ref('')

/** Create document. A new presentation on a server that has templates besides the built-in one asks which to start
 * from; anything else, and a server that cannot list its templates, creates as it always did. The fields are checked
 * first, so that nobody chooses a template and then learns that the name was missing. */
async function create() {
  await listed
  if (newApp.value === 'creates' && doc.value.trim() && user.value.trim() && password.value) {
    const found = await fetchTemplates(origin.value, currentLocale())
    if ('templates' in found && needsChoice(found.templates)) {
      templateError.value = ''
      templateChoice.value = found.templates
      return
    }
  }
  await go('create')
}

/** The template was chosen: the server makes the presentation it starts, and the usual create picks it up. */
async function createFromTemplate(id: string) {
  templateError.value = ''
  busy.value = true
  const started = await startFromTemplate(origin.value, id, currentLocale())
  busy.value = false
  if ('error' in started) {
    templateError.value = started.error
    return
  }
  await go('create', { upload: started.upload, keep: false, template: true })
  if (error.value) templateError.value = error.value
  else templateChoice.value = null
}

function proceed() {
  const waiting = fresh.value
  fresh.value = null
  if (waiting) void enter(waiting.session, waiting.announce)
}

/**
 * Connect. `how` decides the first connection only (the one that finds out what the document is): it creates the
 * document, or comes in with the recovery key and the new password. Every later connection (the session's own, and its
 * reconnects) is an ordinary login with what the person typed, which by then is right.
 */
async function go(how: 'open' | 'create' | 'recover', from?: { upload: string; keep: boolean; description?: string; tags?: string[]; template?: boolean }, onAnswered?: () => void) {
  error.value = ''
  if (wait.waiting.value) return // the server would refuse it anyway, and a wait that is running is not to be restarted
  startingNew.value = false
  await listed // what was typed is looked up in it
  if (how === 'create' && !newApp.value) {
    error.value = t('Choose Table, Text or Slides first.')
    return
  }
  const missing = !doc.value.trim() || !user.value.trim() || !password.value || (how === 'recover' && !recoveryKey.value.trim())
  if (missing) {
    error.value =
      how === 'recover'
        ? t('Fill in the document, your name, the recovery key and a new password.')
        : t('Fill in the document, your name and your password.')
    return
  }
  // A new document is called what was typed; any other is the one that means (a claudia device's ids are not names).
  const target = how === 'create' ? { id: doc.value.trim() } : meant.value
  if ('error' in target) {
    error.value = target.error
    return
  }
  busy.value = true
  let first = true
  const factory = () => {
    const link = new Link({
      url: socketUrl(target.id, { protocol: location.protocol, host: server.value }, (how === 'create' ? newApp.value : docApp.value) || undefined),
      user: user.value.trim(),
      password: password.value,
      create: how === 'create' && first,
      upload: how === 'create' && first ? from?.upload : undefined,
      keepOriginal: from?.keep,
      description: how === 'create' && first ? from?.description : undefined,
      tags: how === 'create' && first ? from?.tags : undefined,
      recoveryKey: how === 'recover' && first ? recoveryKey.value.trim() : undefined,
      locale: currentLocale(),
    })
    first = false
    return link
  }
  let session: ServerSession | null = null
  try {
    // A document is opened or created on the window's claudia device, on protocol 4 (Taiga #1048); a refusal is
    // final and shown below. Protocol 3 stays only for what the device does not do (a recovery key, an upload) and
    // the dialog inside a protocol 3 document (modal, not `onDevice`), until protocol 3 is removed.
    if (how !== 'recover' && !from && (!props.modal || props.onDevice)) {
      if (how === 'open' && (await several.asks(target.id, doc.value.trim()))) return
      const onDevice = await openOnDevice({
        doc: how === 'create' ? 'new' : target.id,
        name: how === 'create' ? doc.value.trim() : undefined,
        url: (id) => socketUrl(id, { protocol: location.protocol, host: server.value }),
        user: user.value.trim(),
        password: password.value,
        create: how === 'create',
        locale: currentLocale(),
      })
      remember('claudia.user', user.value.trim())
      remember('claudia.doc', onDevice.state.doc)
      emit('opened', onDevice)
      return
    }
    session = await openSession(factory, { host: server.value }, onAnswered)
    recoveryKey.value = ''
    const key = session.justCreated ? await session.newRecoveryKey({ quiet: true }) : null
    const announce = !from?.template
    if (key) fresh.value = { session, key, announce }
    else await enter(session, announce)
  } catch (e) {
    const failure = e as { code?: string; message?: string; retryAfter?: number } | null // a ProtocolError, or whatever a link threw
    if (failure?.code === 'too_many_tries' && failure.retryAfter) wait.begin(failure.retryAfter)
    else wait.clear()
    error.value =
      failure?.code === 'too_many_tries'
        ? ''
        : failure?.code === 'unauthorized'
        ? how === 'create'
          ? t('That document exists already — or the name or password is not acceptable. Try Open.')
          : how === 'recover'
            ? t('That recovery key does not fit this document.')
            : t('The name or password is not right (or there is no such document).')
        : (failure?.message ?? t('Could not connect.'))
    session?.close()
  } finally {
    busy.value = false
  }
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
      <nav class="servers" :aria-label="t('My places and collections')">
        <ServerList :servers="servers" :origin="origin" />
        <CollectionList :collections="collections" />
      </nav>

      <div class="main">
        <button v-if="collections.shown !== null" type="button" class="back link" data-testid="all-documents" @click="collections.shown = null">← {{ t('All documents') }}</button>
        <h1>{{ collections.shown ?? (showsAll ? servers.placeLabel : words.headline) }}</h1>
        <p class="sub">
          {{ collections.shown !== null ? t('The documents you put into this collection, on any place.') : showsAll ? t('Tables, texts and slides on this place, and the documents you opened before.') : words.sub }}
        </p>

        <div class="tools">
          <label class="search">
            <span class="sr-only">{{ t('Search') }}</span>
            <input ref="searchField" v-model="query" type="search" name="search" :placeholder="t('Search Mine and {place}', { place: servers.placeLabel })" >
            <kbd>Ctrl+F</kbd>
          </label>
          <button class="btn" type="button" :disabled="busy" @click="chooseFile">{{ t('Open a File…') }}</button>
          <input ref="fileInput" class="sr-only" type="file" :accept="imports.accept" tabindex="-1" aria-hidden="true" @change="imports.picked" >
        </div>
        <p class="hint drop">{{ imports.takes }}</p>
        <p v-if="imports.refusal" class="error refusal" role="alert">{{ imports.refusal }}</p>
        <div role="status">
          <p v-if="notice" class="notice">{{ notice }}</p>
        </div>

        <div class="cols">
          <div>
            <DocumentList
              v-model:tag-filter="tagFilter"
              v-model:app-filter="appFilter"
              :collections="collections"
              :documents="documents"
              :list-error="listError"
              :origin="origin"
              :place-label="servers.placeLabel"
              :place-tags="placeTags"
              :apps="apps"
              :is-suite="isSuite"
              :shows-all="showsAll"
              :shown-app="shownApp"
              :query="query"
              :doc="meantId"
              :doc-app="docApp"
              @choose="choose"
              @choose-mine="chooseMine"
              @details="editDetails"
              @delete="askDelete"
            />
          </div>

        <form @submit.prevent="go(recovering ? 'recover' : 'open')">
          <!-- what the recovery key cannot give back, said before anything is done (D1111, D2123) -->
          <p v-if="recovering" class="hint" data-testid="recovery-loses-notes">
            {{ t('The recovery key gives you a new password and keeps your role. It cannot open your private notes: your scrapbook in this document starts empty again.') }}
          </p>
          <label class="field">{{ t('Document') }}<input ref="docField" v-model="doc" name="document" autocomplete="off" :placeholder="t('budget-2027')" ></label>
          <label class="field">{{ t('Your name') }}<input v-model="user" name="user" autocomplete="username" :placeholder="t('ann')" ></label>
          <label v-if="recovering" class="field">
            {{ t('Recovery key') }}<input v-model="recoveryKey" name="recovery-key" autocomplete="off" spellcheck="false" :placeholder="t('ABCD-EFGH-…')" >
          </label>
          <label class="field">
            {{ recovering ? t('New password') : t('Password') }}
            <PasswordInput v-model="password" name="password" :autocomplete="recovering ? 'new-password' : 'current-password'" />
          </label>
          <p v-if="error" class="error" role="alert">{{ error }}</p>
          <div role="status">
            <p v-if="wait.said.value" class="error wait" data-testid="login-wait">
              {{ wait.said.value }} <span v-if="wait.waiting.value" aria-hidden="true">({{ wait.left.value }} s)</span>
            </p>
          </div>
          <div class="buttons">
            <template v-if="recovering">
              <button class="btn primary" type="submit" :disabled="busy || wait.waiting.value">{{ t('Get back in') }}</button>
              <button class="btn" type="button" :disabled="busy" @click="recovering = false">{{ t('Back') }}</button>
            </template>
            <template v-else>
              <button class="btn primary" type="submit" :disabled="busy || wait.waiting.value">{{ t('Open') }}</button>
            </template>
          </div>
          <p v-if="recovering" class="hint">
            {{ t('The recovery key was shown to the owner when the document was made (or when they made a new one). With it you choose a new password; you keep what you were allowed to do.') }}
          </p>
          <template v-else>
            <p class="hint"><button class="link" type="button" @click="recovering = true">{{ t('I forgot my password') }}</button></p>
            <fieldset v-if="docApp && collections.collections.length" class="in-collections">
              <legend>{{ t('In collections') }}</legend>
              <label v-for="c in collections.collections" :key="c.name" class="check">
                <input type="checkbox" :checked="collections.isIn(c.name, chosenKey)" @change="collections.setIn(c.name, chosenKey, ($event.target as HTMLInputElement).checked)" > {{ c.name }}
              </label>
            </fieldset>
            <div class="new" :class="{ wanted: startingNew }" data-testid="start-new">
              <h3>{{ t('Or start a new one') }}</h3>
              <div v-if="showsAll" class="kinds" role="radiogroup" :aria-label="t('Kind of the new document')">
                <button
                  v-for="a in apps"
                  :key="a"
                  type="button"
                  role="radio"
                  class="kind"
                  :aria-checked="newApp === a"
                  @click="newApp = a"
                >
                  <AppIcon :size="20" :app="a" /> {{ APP_WORDS[a]?.() ?? a }}
                </button>
              </div>
              <button ref="newStart" class="btn" type="button" :disabled="busy" @click="create">{{ t('Create document') }}</button>
              <p class="hint">{{ t('A new document belongs to whoever creates it first. The password protects this document only (at least 8 characters, with a capital letter, a small letter and a digit).') }}</p>
            </div>
          </template>
        </form>
        </div>
      </div>
    </section>
    <NewPresentationDialog
      v-if="templateChoice"
      :templates="templateChoice"
      :busy="busy"
      :error="templateError"
      @create="createFromTemplate"
      @close="templateChoice = null"
    />
    <SeveralFilesDialog v-if="several.question" v-bind="several.question" :busy="several.busy" :error="several.error" @close="several.cancel" @open="several.goOn" />
    <RecoveryKeyDialog v-if="fresh" :recovery-key="fresh.key" :doc="doc.trim()" @done="proceed" />
    <DeleteFromListDialog v-if="deleting" :id="deleting.id" :user="user" :busy="deleteBusy" :error="deleteError" @close="deleting = null" @delete="deleteListed" />
    <DetailsDialog
      v-if="editing"
      :id="editing.id"
      :description="editing.description"
      :tags="editing.tags"
      :user="user"
      :place="servers.placeLabel"
      :counts="placeTags"
      :busy="detailsBusy"
      :error="detailsError"
      @close="editing = null"
      @save="saveEditing"
    />
    <ImportDialog
      v-if="imports.incoming"
      :file="imports.incoming"
      :place="servers.placeLabel"
      :user="user"
      :busy="busy"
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
.servers {
  width: 240px;
  flex: none;
  padding: 14px 10px;
  background: var(--mist);
  border-right: 1px solid var(--line);
  display: flex;
  flex-direction: column;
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
.cols {
  display: grid;
  /* minmax(0, …): a long document name must not push the form out of the card */
  grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr);
  gap: 32px;
}
.cols form {
  min-width: 0;
}
.cols form input {
  width: 100%;
  min-width: 0;
}
.card {
  margin-bottom: 4vh;
}
form {
  display: grid;
  gap: 12px;
  align-content: start;
}
.buttons {
  display: flex;
  gap: 10px;
  margin-top: 4px;
}
.hint {
  color: var(--muted);
  font-size: 12px;
  margin: 0;
}
.error {
  color: var(--rose);
  margin: 0;
}
.refusal {
  margin: 0 0 14px;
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
.notice {
  margin: 0 0 12px;
  padding: 8px 12px;
  border-radius: 9px;
  background: var(--app-soft);
}
.new {
  display: grid;
  gap: 10px;
  margin-top: 8px;
  padding-top: 14px;
  border-top: 1px solid var(--line);
}
/* File ▸ New (D503): the part of the form that makes a new document, marked until the person does something else */
.new.wanted {
  border-top-color: var(--iris);
  box-shadow: inset 3px 0 0 var(--iris);
  padding-left: 10px;
}
h3 {
  font: 600 13px var(--font-ui);
  margin: 0;
}
.kinds {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 6px;
}
.kind {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px;
  border: 1px solid var(--line-field);
  border-radius: 9px;
  background: var(--surface);
  color: var(--text);
  font: 500 12.5px var(--font-ui);
  cursor: pointer;
}
.kind[aria-checked='true'] {
  border-width: 2px;
  border-color: var(--text);
  font-weight: 600;
}
.in-collections {
  border: none;
  padding: 0;
  margin: 0;
  display: grid;
  gap: 4px;
}
.in-collections legend {
  font: 500 12px var(--font-ui);
  color: var(--muted);
  margin-bottom: 4px;
}
.check {
  display: flex;
  gap: 8px;
  align-items: center;
  font-size: 13px;
}
@media (max-width: 736px) {
  .cols {
    grid-template-columns: 1fr;
  }
  .card {
    flex-direction: column;
  }
  .servers {
    width: 100%;
    border-right: none;
    border-bottom: 1px solid var(--line);
  }
  .main {
    padding: 24px 20px;
  }
}
</style>
