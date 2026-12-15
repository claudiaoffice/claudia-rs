// The servers of the start page's sidebar (CODE-39): which places there are, connecting to another one, renaming one.
//
// In a plain browser the places are this browser's own bookmarks (`localStorage`, per origin), and going to another
// one is a full navigation there, never an in-page fetch to another origin (the page and its socket share one origin,
// D115). In a Claudia desktop shell the shell keeps the list (one per app, across servers) and connecting is its job:
// it checks the server, then shows it in the same window; a page that navigated there itself would be handed to the
// person's browser.

import { computed, ref, watch, type Ref } from 'vue'
import { translate as t } from './i18n'
import { list, normalizeServerInput, rename as renameBookmark, upsert, withBookmark, withRenamed, adminUrl, type Bookmark } from './server-bookmarks'
import type { ShellBridge } from './shell-bridge'
import type { Store } from './storage'

/** What the server list needs of the shell. */
export type ServerShell = Pick<ShellBridge, 'ready' | 'hasServerList' | 'servers' | 'canConnect' | 'connect' | 'sendServers'>

export interface ServerListOptions {
  /** The server this page is on, as `protocol//host`. */
  origin: Ref<string>
  shell: Ref<ServerShell | null>
  /** Is this page in a native shell at all (whether or not its bridge is there yet)? */
  inShell: boolean
  /** This page's protocol, for an address typed without one. */
  protocol: string
  /** Leave this page for `url`. */
  navigate: (url: string) => void
  /** Where a browser keeps its bookmarks; the browser's own storage when not given. */
  storage?: Store
}

/** The host of a bookmark's origin, or the origin itself when it is not an address. */
export function hostOf(origin: string): string {
  try {
    return new URL(origin).host
  } catch {
    return origin
  }
}

export function useServerList({ origin, shell, inShell, protocol, navigate, storage }: ServerListOptions) {
  const stored = ref<Bookmark[]>(list(storage))
  const viaShell = computed(() => shell.value?.hasServerList === true)
  const bookmarks = computed<Bookmark[]>(() => (viaShell.value ? (shell.value?.servers ?? []) : stored.value))
  /** The place shown, in the sidebar's words. */
  const placeLabel = computed(() => bookmarks.value.find((b) => b.origin === origin.value)?.label ?? hostOf(origin.value))
  /** The label to give the server this page is on once it is clear where the list lives (see `settle`). */
  let pendingLabel = ''

  /** Connecting through the shell, and why it could not. */
  const connectPending = ref(false)
  const connectError = ref('')

  /** The label the server suggests for itself; it is given to the bookmark at the next `settle`. */
  function offerLabel(label: string) {
    pendingLabel = label
  }

  /** Remember this server under the label offered: in this browser's bookmarks, or — in a shell that keeps the list —
   * by refreshing the label of its entry (the shell added the server itself when it connected to it). Waits for the
   * shell's `welcome` and its list first. */
  function settle() {
    if (!pendingLabel) return
    const bridge = shell.value
    if (inShell && bridge && !bridge.ready) return
    if (!inShell || !bridge || !bridge.hasServerList) {
      stored.value = upsert(origin.value, pendingLabel, storage)
    } else {
      if (bridge.servers === null) return
      const entry = bridge.servers.find((b) => b.origin === origin.value)
      if (entry && !entry.custom && !entry.local && !entry.shared && entry.label !== pendingLabel) {
        bridge.sendServers(withBookmark(bridge.servers, origin.value, pendingLabel))
      }
    }
    pendingLabel = ''
  }
  watch(() => [shell.value?.ready, shell.value?.hasServerList, shell.value?.servers], settle)

  /** Ask the shell to show another server in this window; it answers with that server's page, or with why not. */
  function connectInShell(address: string) {
    connectError.value = ''
    connectPending.value = true
    shell.value?.connect(address)
  }

  /** The shell could not show that server. */
  function connectFailed(message: string) {
    connectPending.value = false
    connectError.value = message
  }

  /** Go to `address` (a place's origin), or to `page` on it in a browser. */
  function openOn(address: string, page: string) {
    if (shell.value?.canConnect) connectInShell(address)
    else navigate(page)
  }

  function switchTo(bookmark: Bookmark) {
    if (bookmark.origin !== origin.value) openOn(bookmark.origin, `${bookmark.origin}/`)
  }

  /** That server's settings pages — reachable from here even for a server nobody has opened a document on yet. */
  function manage(bookmark: Bookmark) {
    navigate(adminUrl(bookmark.origin))
  }

  /** A person's own name for a bookmark: in the shell's list, or in this browser's. */
  function rename(bookmark: string, label: string) {
    if (viaShell.value) shell.value?.sendServers(withRenamed(bookmarks.value, bookmark, label))
    else stored.value = renameBookmark(bookmark, label, storage)
  }

  /** "+ Connect to a server…" is opened again: what went wrong last time is no longer said. */
  function startConnect() {
    connectError.value = ''
  }

  /** Go to an address typed by hand. In a shell it goes to the shell as typed (it knows what a bare host means and
   * which addresses it accepts); in a browser it is a full navigation to it, which lands back on this page at that
   * server's own origin and bookmarks it there. */
  function goToTyped(address: string) {
    if (shell.value?.canConnect) {
      const typed = address.trim()
      if (typed) connectInShell(typed)
      else connectError.value = t('Type a server address.')
      return
    }
    const target = normalizeServerInput(address, protocol)
    if (target) navigate(`${target}/`)
    else connectError.value = t('Type a server address.')
  }

  return {
    bookmarks,
    viaShell,
    placeLabel,
    connectPending,
    connectError,
    offerLabel,
    settle,
    connectInShell,
    connectFailed,
    openOn,
    switchTo,
    manage,
    rename,
    startConnect,
    goToTyped,
  }
}

export type ServerList = ReturnType<typeof useServerList>
