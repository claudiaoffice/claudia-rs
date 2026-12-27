<script setup lang="ts">
import { ref, shallowRef, watch, watchEffect } from 'vue'
import { openedFromDocument } from '~/lib/switch-session'
import { isSlides, isText, type AnySession, type LeaveOptions } from '~/lib/open'
import { setPageLanguage } from '~/lib/i18n'
import { labelOf } from '~/lib/document-choice'
import { tabTitle } from '~/lib/shell-bridge'
import { rememberSetupCode, takeCodeFromAddress } from '~/lib/setup-code'
import type { SlideSession } from '~/lib/slide-session'
import type { ComposesWindowSession } from '~/lib/window-session'
import type { Session } from '~/lib/session'

// The server settings pages (E3.11) live at `/admin/` on this same bundle: there is no router anywhere in this
// app, so this is the one branch on the URL path, checked once since the path never changes without a real
// navigation (switching servers, and leaving the admin pages, are both full page loads — see server-bookmarks.ts).
const isAdmin = location.pathname === '/admin' || location.pathname.startsWith('/admin/')

// A link from the server's log carries its setup code in the fragment (D1372): kept for this tab, gone from the address.
const linkCode = takeCodeFromAddress(location, history)
if (linkCode) rememberSetupCode(linkCode, 'link')

const session = shallowRef<AnySession | null>(null)
/** Counts the documents shown: each has a window of its own, also when one is opened from inside another of its app. */
const shownCount = ref(0)
watch(session, () => shownCount.value++, { flush: 'sync' })
/** File ▸ New asks to land on a blank document name, not the one just closed (File ▸ Open / Close document do not). */
const startFresh = ref(false)
/** The document the front page has chosen from the start, by its id. */
const choose = ref('')

function leave(opts?: LeaveOptions) {
  session.value?.close()
  session.value = null
  startFresh.value = !!opts?.startFresh
  choose.value = opts?.choose ?? ''
}

// File ▸ Open… inside a document opened another one: this window shows it now, and the one before is closed.
watch(openedFromDocument, (next) => {
  if (!next) return
  session.value?.close()
  session.value = next
  openedFromDocument.value = null
})

// Each app has its colour (tokens.css); the open dialog sets it for the app of the documents it lists. The tab
// title follows the same switch and names the document too, so a person with several documents open in different
// tabs can tell them apart (previously every tab read "claudia computes", nuxt.config.ts's default).
watchEffect(() => {
  const shown = session.value
  if (shown) document.documentElement.dataset.app = shown.state.app
  document.title = tabTitle(shown?.state.app, shown ? labelOf({ id: shown.state.doc, name: shown.state.name }) : undefined)
  // The open dialog and the admin pages are English only; a workspace declares its own language once its catalog loads.
  if (!shown) setPageLanguage('en')
})
</script>

<template>
  <AdminApp v-if="isAdmin" />
  <TextWorkspace v-else-if="session && isText(session)" :key="shownCount" :session="session as ComposesWindowSession" @leave="leave" />
  <SlideWorkspace v-else-if="session && isSlides(session)" :key="shownCount" :session="session as SlideSession" @leave="leave" />
  <SheetWorkspace v-else-if="session" :key="shownCount" :session="session as Session" @leave="leave" />
  <OpenDialog v-else :start-fresh="startFresh" :choose="choose" @opened="(s: AnySession) => (session = s)" />
</template>
