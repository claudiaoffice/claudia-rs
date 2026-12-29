<script setup lang="ts">
// What a document window has, whatever the app: the top bar, the menus, the panel with history and chat, the notices,
// the keys for undo and redo, the dialogs to save, share, hand over, export and delete, and the "not connected
// any more" screen. computes, composes and creates all mount it; each fills in the rest through the slots: `toolbar`
// (under the menus), the main area (default), `side-top` (above the panel's tabs), `footer`, and `overlay` (its own
// dialogs and popovers). The menus are the app's, assembled from the one definition (`lib/menus/`, D1644): the frame
// draws them, reports their states to a native shell, runs what the shell asks, and listens for their keys.
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import type { DocumentWindowSession } from '~/lib/window-session'
import type { Thing } from '~/lib/chat-references'
import type { FrameDialog } from '~/lib/menus/window-handlers'
import type { Picked } from '~/lib/redaction'
import type { AssembledMenus } from '~/lib/menus/assemble'
import { cycleRegions, windowRegions } from '~/lib/regions'
import { actionShortcuts, chordLabel, installWindowShortcuts, regionShortcuts, type ShortcutDef } from '~/lib/shortcuts'
import { createShellBridge } from '~/lib/shell-bridge'
import type { AnySession, LeaveOptions } from '~/lib/open'
import { openedFromDocument } from '~/lib/switch-session'
import { labelOf } from '~/lib/document-choice'
import { useNoticeSaid } from '~/lib/notice-said'
import type { ScrapbookHost, ScrapbookPin } from '~/lib/scrapbook'
import { panels } from '~/lib/floating-panels'
import { scrapbookOf } from '~/lib/scrapbook-store'
import type { ServerExportFormat } from '~/components/dialogs/ExportFormatDialog.vue'
import type { ExportFormat } from '~/lib/export-formats'
import { useI18n } from '~/lib/i18n'

const { t } = useI18n()

const props = withDefaults(
  defineProps<{
    session: DocumentWindowSession
    app: 'computes' | 'composes' | 'creates'
    menus: AssembledMenus
    /** What File ▸ Export… offers. */
    exportFormats?: ExportFormat[]
    /** The same of an app that is still on protocol 3 (#1138), with a dialog of its own. */
    serverFormats?: ServerExportFormat[]
    /** This app's own shortcuts, with rules of their own (only while typing, say), on top of the menus' (D122). */
    extraShortcuts?: ShortcutDef[]
    /** Preferences ▸ Shortcuts: what is not a single key chord (the mouse, typing), as [keys, what it does]. */
    shortcutNotes?: [string, string][]
    /** What the scrapbook needs from the document (the words selected, a place, sharing); `null` where the app has
     * none yet (E16.7). */
    scrapbookHost?: ScrapbookHost | null
  }>(),
  { exportFormats: () => [], serverFormats: undefined, extraShortcuts: () => [], shortcutNotes: () => [], scrapbookHost: null },
)
const emit = defineEmits<{ leave: [opts?: LeaveOptions]; saved: []; editStyle: [style: string] }>()

const state = props.session.state
/** The device or server the document is on, for what is asked over HTTP. */
const origin = computed(() => `${location.protocol}//${state.host || location.host}`)
/** The document is on the person's own claudia device, whose offers show here too (E18.14). */
const onDevice = !!props.session.builtActions
/** The person is the document's only user, as far as the session can tell: then sending it says that nobody else can open
 *  it (mock 3, D). */
const onlyUser = ref(false)
async function countUsers() {
  // A session without the list of users says so to the person who asks for it.
  const known = props.session.builtActions?.has('file.manage.share') ?? true
  const users = known ? await props.session.account.roster() : false
  onlyUser.value = users !== false && users.length === 1
}
const panelOpen = ref(true)
const dialog = ref<FrameDialog | null>(null)
const panel = ref<{
  ask: (text?: string) => void
  openHelp: (mode?: 'how-to' | 'docs', topic?: string) => void
  replay: () => void
  reference: (thing: Thing) => void
  pickToRedact: () => void
  clearRedactionPick: () => void
} | null>(null)
/** What the person picked to redact, while the dialog for it is open (E3.14). */
const redaction = ref<Picked | null>(null)
const frame = ref<HTMLElement | null>(null)
const main = ref<HTMLElement | null>(null)
/** View ▸ Scrapbook (E16.7): open or not, and the panel while it is. A viewer has none (D1118). */
const scrapbookOpen = ref(false)
const scrapbook = ref<{ focusJot: () => Promise<void>; pin: (spot?: ScrapbookPin | null) => Promise<void>; front: () => void } | null>(null)
const hasScrapbook = computed(() => state.me.role !== 'viewer')
/** Where the floating panels open (D1120): over History & Chat, from under the toolbar to the status bar. The frame
 * measures where its main part is and says so to them (`--float-top`, `--float-bottom`). */
const floatAt = ref({ top: 126, bottom: 36 })
/** The one button of the screen shown while the document cannot be worked on (waiting, closed). It takes the focus
 * when that screen comes up, so the keyboard is not left on the document behind it (E11.6). */
const goneAction = ref<HTMLButtonElement | null>(null)
watch(
  () => state.status,
  (status) => {
    if (status === 'waiting' || status === 'closed') void nextTick(() => goneAction.value?.focus())
  },
)

/** F6 / Shift+F6: on to the next (or back to the previous) part of the window (WCAG 2.1.2, 2.4.1). */
function moveBetweenRegions(backwards: boolean) {
  if (frame.value) cycleRegions(windowRegions(frame.value), document.activeElement, backwards)
}

/** Save a checkpoint. What is still being typed is sent first, so the checkpoint holds it (composes, `flush`). */
async function checkpoint(label: string | null) {
  dialog.value = null
  await props.session.flush()
  if (await props.session.saveCheckpoint(label || null)) props.session.notice(t('Checkpoint saved.'))
  emit('saved')
}

/** Open one of the window's own dialogs. A download has the document as it stands this instant, so whatever is still being
 * typed is sent first; the export sends it when Export is pressed. */
async function openDialog(name: FrameDialog) {
  if (name === 'download') await props.session.flush()
  if (name === 'redact') return pickToRedact()
  if (name === 'send') await countUsers()
  dialog.value = name
}

/** File ▸ Manage ▸ Redact History…: the panel opens with a pick box on every row it may redact (E3.14, D727); the
 * dialog opens once something is picked. */
function pickToRedact() {
  panelOpen.value = true
  setTimeout(() => panel.value?.pickToRedact(), 0)
}
async function redact(picked: Picked) {
  await props.session.flush() // what is still being typed belongs to the history that is planned
  redaction.value = picked
}
function redacted() {
  redaction.value = null
  panel.value?.clearRedactionPick()
}

/** File ▸ Open… opened another document: the window shows it in place of this one (`app.vue`). */
function showOpened(next: AnySession) {
  dialog.value = null
  openedFromDocument.value = next
}

/** Open the panel with the cursor in the chat box, ready to write to the ai. */
function ask(text = '@ai ') {
  panelOpen.value = true
  setTimeout(() => panel.value?.ask(text), 0)
}

/** View ▸ Replay history…: open the panel and start looking at the document as it was (E5.19, D551). */
function replayHistory() {
  panelOpen.value = true
  setTimeout(() => panel.value?.replay(), 0)
}

/** Edit ▸ Reference in Chat: a reference to this thing goes into the message being written (E5.20, D551). */
async function referenceThing(id: string) {
  const thing = await props.session.thingToReference(id)
  if (!thing) return props.session.notice(t('That cannot be pointed at yet.'), 'warning')
  panelOpen.value = true
  setTimeout(() => panel.value?.reference(thing), 0)
}

/** Help ▸ "How do I…?" / "Documentation" (D125's stubs, real now: E13.5), and a link to one `topic` from the app. The
 * dock opens if it was closed, so the help is on the screen where the person asked for it. */
function openHelp(mode?: 'how-to' | 'docs', topic?: string) {
  panelOpen.value = true
  setTimeout(() => panel.value?.openHelp(mode, topic), 0)
}

// D122: the window's own keys and the app's, in one list that both the window's key handler and Preferences ▸ Shortcuts
// read, so the dialog shows exactly what is wired. Then every action's key from the one table of all clients (UX-35):
// it runs as its entry would, or says why it does not fit now (D1604), also for an entry the menu leaves out.
const shortcuts = computed<ShortcutDef[]>(() => {
  const own = [...regionShortcuts({ next: () => moveBetweenRegions(false), previous: () => moveBetweenRegions(true) }), ...props.extraShortcuts]
  return [...own, ...actionShortcuts(props.menus.actions, props.menus.run, new Set(own.map((d) => d.id)))]
})
installWindowShortcuts(() => shortcuts.value)

/** Preferences ▸ Shortcuts (D1604): every action, judged when the dialog opens, and the window's keys that are no entry. */
const listing = computed(() => (dialog.value === 'shortcuts' ? props.menus.listing() : []))
const otherKeys = computed(() => {
  const listed = new Set(listing.value.flatMap((group) => group.rows.map((row) => row.id)))
  return shortcuts.value.filter((s) => !listed.has(s.id)).map((s) => ({ label: s.label, keys: chordLabel(s.chord) }))
})

/** The scrapbook's window entries: View ▸ Scrapbook, Edit ▸ Jot to Scrapbook…, Edit ▸ Pin to Selection (D1119). Its
 * key closes it when it is on top, and brings it forward when it lies under Search & replace (D1120). */
function toggleScrapbook() {
  if (!hasScrapbook.value) return
  if (!scrapbookOpen.value) return void (scrapbookOpen.value = true)
  if (panels.onTop('scrapbook')) scrapbookOpen.value = false
  else scrapbook.value?.front()
}
async function showScrapbook() {
  if (!hasScrapbook.value) return null
  scrapbookOpen.value = true
  await new Promise((resolve) => setTimeout(resolve, 0))
  scrapbook.value?.front()
  return scrapbook.value
}
async function jot() {
  await (await showScrapbook())?.focusJot()
}
/** Alt+P: the words selected are read before the panel opens and takes the focus. */
async function pinToSelection() {
  const spot = props.scrapbookHost?.selection() ?? null
  await (await showScrapbook())?.pin(spot)
}

// a flag in the margin was clicked: the scrapbook opens (or comes forward) on the notes pinned there
watch(
  () => scrapbookOf(props.session).state.pinnedTo,
  (element) => {
    if (element !== null) void showScrapbook()
  },
)

function measure() {
  const rect = main.value?.getBoundingClientRect()
  if (rect) floatAt.value = { top: Math.round(rect.top), bottom: Math.round(window.innerHeight - rect.bottom) }
}
let watcher: ResizeObserver | undefined
onMounted(() => {
  // her notes, for the panel and the flags in the margin; a viewer has none (D1118)
  if (hasScrapbook.value) void scrapbookOf(props.session).load()
  measure()
  if (typeof ResizeObserver !== 'undefined' && main.value) {
    watcher = new ResizeObserver(measure)
    watcher.observe(main.value)
  }
  window.addEventListener('resize', measure)
})
onBeforeUnmount(() => {
  watcher?.disconnect()
  window.removeEventListener('resize', measure)
})

defineExpose({
  checkpoint,
  ask,
  openHelp,
  replayHistory,
  referenceThing,
  openDialog,
  /** View ▸ History and chat (D120's shared block) toggles the one `panelOpen` this frame owns — exposed as a
   * getter/setter pair, not the ref itself, so the parent's own `computed` menus still track it correctly. */
  isPanelOpen: () => panelOpen.value,
  togglePanel: () => (panelOpen.value = !panelOpen.value),
  isScrapbookOpen: () => scrapbookOpen.value,
  toggleScrapbook,
  jot,
  pinToSelection,
  /** In one of the desktop apps, whose shell is there, not in a browser tab. */
  inDesktopApp: () => shell.ready,
})

// The shell bridge is wired here, not per app: the menus (built by the parent) are what state is reported for, and
// the frame is what every document mounts.
// `reactive` as `createShellBridge`'s `wrap` (not wrapping its return value) so the template's `shell.nativeMenu`
// re-renders once the shell's `welcome` message actually arrives: `window.__claudiaShell.receive` must call back
// into the reactive bridge itself, or `welcome`'s capabilities land outside Vue's dependency tracking. The cast is
// `reactive()`'s own return type (`Reactive<ShellBridge>`) structurally losing `ShellBridge`'s private fields --
// still there at runtime, just invisible to this particular structural check.
const shell = createShellBridge(props.app, undefined, (bridge) => reactive(bridge) as typeof bridge, 'document')
shell.onAction((id, target) => void props.menus.run(id, target === 'on' || target === 'off' ? target : undefined))
onBeforeUnmount(() => shell.detach())
// again once the shell has said welcome: a report before it reaches nobody
watch(() => [props.menus.states, props.menus.empty, shell.ready] as const, ([states, empty]) => shell.reportStates(states, empty), { immediate: true })
// E2.14, D2207: the document gets my public key once the desktop app can sign and the session is open, whichever comes
// last (a reload that ran before the shell's welcome found no shell to ask)
watch(
  () => shell.canSign && state.status === 'open',
  (ready) => {
    if (ready) void props.session.giveSigningKey()
  },
)

// A notice goes away by itself.
let timer: ReturnType<typeof setTimeout> | undefined
watch(
  () => state.notice?.id,
  (id) => {
    clearTimeout(timer)
    if (id !== undefined) timer = setTimeout(() => state.notice?.id === id && (state.notice = null), 6000)
  },
)
onBeforeUnmount(() => clearTimeout(timer))
const noticeSaid = useNoticeSaid(() => state.notice)
/** The bar across the window: the session's own sentence where it has one, else the one for a lost connection. */
const bar = computed(() => state.bar ?? (state.status === 'reconnecting' ? t('The connection was lost. Trying to get back… what you do now is not saved.') : ''))
</script>

<template>
  <div ref="frame" class="frame" :class="{ wide: !panelOpen }" :style="{ '--float-top': `${floatAt.top}px`, '--float-bottom': `${floatAt.bottom}px` }">
    <!-- One header around every bar above the document, so that the page has exactly one banner landmark (UX-32). -->
    <header class="top">
      <TopBar :session="session" />
      <div role="status">
        <div v-if="state.preview" class="banner preview" data-testid="redaction-preview">{{ t('Preview of the redaction: the marked places as they would be. Nothing has changed yet.') }}</div>
      </div>
      <div v-if="bar" class="banner" role="alert" data-testid="window-bar">{{ bar }}</div>
      <MenuBar data-region="menus" :class="{ hidden: shell.nativeMenu }" :menus="menus.bar" />
      <FontNotice :session="session" @fonts="dialog = 'fonts'" />
      <slot name="toolbar" />
    </header>
    <div ref="main" class="main" :class="{ wide: !panelOpen }">
      <main class="document"><slot /></main>
      <DockHandle :open="panelOpen" controls="history-and-chat" @toggle="panelOpen = !panelOpen" />
      <SidePanel v-show="panelOpen" id="history-and-chat" ref="panel" data-region="panel" :session="session" @redact="redact">
        <template #top><slot name="side-top" /></template>
      </SidePanel>
    </div>
    <ScrapbookPanel v-if="scrapbookOpen && hasScrapbook" ref="scrapbook" :session="session" :host="scrapbookHost" @close="scrapbookOpen = false" />
    <BackChip :session="session" />
    <slot name="footer" />

    <PromptDialog
      v-if="dialog === 'checkpoint'"
      :title="t('Save new checkpoint')"
      :label="t('Name of this state (you can leave it empty)')"
      :ok="t('Save')"
      :placeholder="t('before the review')"
      @ok="checkpoint"
      @close="dialog = null"
    />
    <InviteDialog
      v-if="dialog === 'share' && session.invitations"
      :invitations="session.invitations"
      :doc="labelOf({ id: state.doc, name: state.name })"
      :document="{ id: state.doc, name: state.name ?? '', app }"
      :me="state.me"
      :changes="state.peopleChanges ?? 0"
      @close="dialog = null"
    />
    <ShareDialog v-else-if="dialog === 'share'" :session="session" @close="dialog = null" />
    <SendDocumentDialog
      v-if="dialog === 'send'"
      :document="state.doc"
      :name="state.name ?? ''"
      :app="app"
      :only-user="onlyUser"
      @close="dialog = null"
      @share="dialog = 'share'"
    />
    <MyRoleDialog v-if="dialog === 'my-role'" :session="session" @close="dialog = null" @choose="(step) => (dialog = step)" />
    <HandOverDialog v-if="dialog === 'hand-over'" :session="session" @close="dialog = null" />
    <AcceptOwnershipDialog v-if="dialog === 'accept-owner'" :session="session" @close="dialog = null" />
    <ChangePasswordDialog
      v-if="dialog === 'change-password'"
      :session="session"
      @close="dialog = null"
      @changed="((dialog = null), session.notice(t('Your password for {doc} is changed.', { doc: session.state.doc }), 'info'))"
    />
    <LeaveDocumentDialog v-if="dialog === 'leave'" :session="session" @close="dialog = null" @left="((dialog = null), emit('leave'))" />
    <DownloadDialog v-if="dialog === 'download'" :session="session" @close="dialog = null" />
    <ExportFormatDialog v-if="dialog === 'export-format' && serverFormats" :session="session" :formats="serverFormats" @close="dialog = null" />
    <ExportDialog v-else-if="dialog === 'export-format'" :session="session" :app="app" :formats="exportFormats" @close="dialog = null" />
    <RedactionDialog v-if="redaction" :session="session" :picked="redaction" @close="redaction = null" @done="redacted" />
    <ShortcutsDialog v-if="dialog === 'shortcuts'" :groups="listing" :others="otherKeys" :extra="shortcutNotes" @close="dialog = null" />
    <AboutDialog v-if="dialog === 'about'" :app="app" @close="dialog = null" />
    <AiConsentDialog v-if="dialog === 'ai'" :session="session" @close="dialog = null" />
    <SigningDialog v-if="dialog === 'signing'" @close="dialog = null" @signed="session.giveSigningKey()" />
    <FontsDialog v-if="dialog === 'fonts'" :session="session" @close="dialog = null" @edit-style="(style) => ((dialog = null), emit('editStyle', style))" />
    <OpenDialog
      v-if="dialog === 'open' || dialog === 'open-file'"
      modal
      :on-device="!!session.builtActions"
      :pick-file="dialog === 'open-file'"
      :shell-bridge="shell"
      @close="dialog = null"
      @opened="showOpened"
    />
    <slot name="overlay" />
    <OfferNotices v-if="onDevice" data-region="offers" @open="(document) => emit('leave', { choose: document })" />

    <!-- the toast is for the eyes; a screen reader is told by the region below it, which is always there (UX-88) -->
    <!-- one toast per notice (keyed): the same sentence said again shows again, not as the one already there (UX-69) -->
    <div v-if="state.notice" :key="state.notice.id" class="toast" :class="state.notice.kind" @click="state.notice = null">
      <span aria-hidden="true">{{ state.notice.text }}</span>
      <!-- what the notice offers (Undo, D1750): buttons a pointer reaches; the keyboard has its own way to each -->
      <button v-for="action in state.notice.actions ?? []" :key="action.label" type="button" class="offer" @click.stop="(action.run(), (state.notice = null))">{{ action.label }}</button>
    </div>
    <p class="sr-only" role="status" data-testid="notice-said">{{ noticeSaid }}</p>

    <div v-if="state.status === 'waiting'" class="gone" role="alertdialog" aria-modal="true" aria-labelledby="gone-title" aria-describedby="gone-said" data-testid="waiting-for-an-editor">
      <div>
        <h2 id="gone-title">{{ state.doc || t('This document') }}</h2>
        <p id="gone-said">{{ state.error }}</p>
        <p class="trying">{{ t('Trying again every few seconds…') }}</p>
        <button ref="goneAction" class="btn" type="button" @click="emit('leave')">{{ t('Close') }}</button>
      </div>
    </div>

    <OutScreen
      v-if="state.out && session.invitations && session.lostFile"
      :why="state.out"
      :name="labelOf({ id: state.doc, name: state.name })"
      :invitations="session.invitations"
      :text="session.lostFile.text"
      @leave="emit('leave')"
    />
    <LostFileScreen
      v-else-if="state.status === 'closed' && state.fileLost && session.lostFile"
      :why="state.fileLost"
      :name="labelOf({ id: state.doc, name: state.name })"
      :doc="state.doc"
      :origin="origin"
      :lost-file="session.lostFile"
      @leave="emit('leave')"
    />
    <div v-else-if="state.status === 'closed'" class="gone" role="alertdialog" aria-modal="true" aria-labelledby="gone-title" aria-describedby="gone-said">
      <div>
        <h2 id="gone-title">{{ t('You are not connected any more') }}</h2>
        <p id="gone-said">{{ state.error || t('The connection was closed.') }}</p>
        <button ref="goneAction" class="btn primary" type="button" @click="emit('leave')">{{ t('Back to the documents') }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped src="../../assets/document-overlays.css"></style>
<style scoped>
.frame {
  height: 100%;
  display: flex;
  flex-direction: column;
  position: relative;
  /* How much of the right edge History and chat takes (the column of `.main`): the chart and pivot panels keep to the
   * left of it. Search & replace and the scrapbook open over it instead (D1120, `--float-top`, `--float-bottom`). */
  --dock-width: 340px;
}
.frame.wide {
  --dock-width: 0px;
}
.top {
  display: flex;
  flex-direction: column;
}
.main {
  flex: 1;
  position: relative; /* for the tab on the dock's border (DockHandle) */
  display: grid;
  grid-template-columns: minmax(0, 1fr) 340px;
  min-height: 0;
}
.main.wide {
  grid-template-columns: minmax(0, 1fr);
}
.document {
  display: grid;
  grid-template: minmax(0, 1fr) / minmax(0, 1fr);
  min-height: 0;
}
/* The preview of a redaction (D721): the colour of the marks, and words that say nothing has changed yet. */
.banner.preview {
  background: var(--iris);
  color: #fff;
}
.toast {
  position: absolute;
  left: 50%;
  bottom: 54px;
  transform: translateX(-50%);
  max-width: min(560px, calc(100% - 32px));
  background: var(--ink);
  color: var(--paper);
  padding: 9px 16px;
  border-radius: 999px;
  box-shadow: var(--shadow);
  z-index: 50;
  cursor: pointer;
}
.toast .offer {
  margin-left: 12px;
  border: 0;
  border-radius: 999px;
  padding: 2px 10px;
  background: var(--paper);
  color: var(--ink);
  font: inherit;
  font-weight: 600;
}
.toast.warning {
  background: var(--apricot);
  color: var(--ink);
}
.toast.error {
  background: var(--rose);
  color: #fff;
}
@media (max-width: 736px) {
  .frame {
    --dock-width: 0px;
  }
  .main {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) 40%;
  }
}
</style>
