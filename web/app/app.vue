<script setup lang="ts">
import { ref, shallowRef, watch, watchEffect } from 'vue'
import { openedFromDocument } from '~/lib/switch-session'
import { isSlides, isText, type AnySession } from '~/lib/open'
import { setPageLanguage } from '~/lib/i18n'
import { labelOf } from '~/lib/document-choice'
import { tabTitle } from '~/lib/shell-bridge'
import { rememberSetupCode, takeCodeFromAddress } from '~/lib/setup-code'
import type { SlideSession } from '~/lib/slide-session'
import type { TextSession } from '~/lib/text-session'
import type { Session } from '~/lib/session'
import type { DeviceComposesSession } from '~/lib/protocol-4/device-composes-session'

// The server settings pages (E3.11) live at `/admin/` on this same bundle: there is no router anywhere in this
// app, so this is the one branch on the URL path, checked once since the path never changes without a real
// navigation (switching servers, and leaving the admin pages, are both full page loads — see server-bookmarks.ts).
const isAdmin = location.pathname === '/admin' || location.pathname.startsWith('/admin/')

// A link from the server's log carries its setup code in the fragment (D1372): kept for this tab, gone from the address.
const linkCode = takeCodeFromAddress(location, history)
if (linkCode) rememberSetupCode(linkCode, 'link')

const session = shallowRef<AnySession | null>(null)
/** A composes window on a claudia device, on protocol 4 (Taiga #1048), instead of `session`. */
const onDevice = shallowRef<DeviceComposesSession | null>(null)
/** File ▸ New asks to land on a blank document name, not the one just closed (File ▸ Open / Close document do not). */
const startFresh = ref(false)

function leave(opts?: { startFresh?: boolean }) {
  session.value?.close()
  session.value = null
  onDevice.value?.close()
  onDevice.value = null
  startFresh.value = !!opts?.startFresh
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
  const shown = session.value ?? onDevice.value
  if (shown) document.documentElement.dataset.app = shown.state.app
  const device = onDevice.value?.state
  document.title = tabTitle(shown?.state.app, device ? labelOf({ id: device.doc, name: device.name }) : shown?.state.doc)
  // The open dialog and the admin pages are English only; a workspace declares its own language once its catalog loads.
  if (!shown) setPageLanguage('en')
})
</script>

<template>
  <AdminApp v-if="isAdmin" />
  <DeviceComposesWindow v-else-if="onDevice" :session="onDevice" @leave="leave" />
  <TextWorkspace v-else-if="session && isText(session)" :session="session as TextSession" @leave="leave" />
  <SlideWorkspace v-else-if="session && isSlides(session)" :session="session as SlideSession" @leave="leave" />
  <SheetWorkspace v-else-if="session" :session="session as Session" @leave="leave" />
  <OpenDialog v-else :start-fresh="startFresh" @opened="(s: AnySession) => (session = s)" @on-device="(s: DeviceComposesSession) => (onDevice = s)" />
</template>
