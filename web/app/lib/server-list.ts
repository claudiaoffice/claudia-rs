// The servers of protocol 3 the start page still knows (CODE-39): what this one is called, and going to another one for a
// document of Mine. The places of a claudia device are its own (`this-device.ts`); this goes with protocol 3 (Taiga #1138).
//
// In a plain browser the places are this browser's own bookmarks (`localStorage`, per origin), and going to another
// one is a full navigation there, never an in-page fetch to another origin (the page and its socket share one origin,
// D115). In a Claudia desktop shell the shell keeps the list (one per app, across servers) and connecting is its job:
// it checks the server, then shows it in the same window; a page that navigated there itself would be handed to the
// person's browser.

import { computed, ref, watch, type Ref } from 'vue'
import { list, upsert, withBookmark, type Bookmark } from './server-bookmarks'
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

export function useServerList({ origin, shell, inShell, navigate, storage }: ServerListOptions) {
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
  }
}

export type ServerList = ReturnType<typeof useServerList>
