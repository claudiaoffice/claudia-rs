// Pure helpers for the connection health indicator (E3.11, "knowing which server you're on" — canvas note s5): which
// server a session is actually showing, in what words, and where its settings pages are. Kept free of Vue and the
// DOM so they're tested directly; ConnectionIndicator.vue only wires these to the button and its tooltip.
import { adminUrl, list as listBookmarks, type Bookmark } from './server-bookmarks'
import type { BaseState } from './base-session'

import { translate as t } from './i18n'
export type ConnectionStatus = BaseState['status']

/** The server a session is actually talking to, as an origin (`protocol://host`). `host` is blank until a session
 * has one (base-session.ts's `SessionOptions.host`); the page's own host stands in until then — before the Open
 * dialog's `?server=`/bookmark switching, that is always the right answer anyway. */
export function resolveOrigin(host: string, protocol: string, pageHost: string): string {
  return `${protocol}//${host || pageHost}`
}

/** The label to show for `origin`: a bookmark's own label (server-bookmarks.ts) once one exists for it — set the
 * moment it is first connected to and renamed at will from then on — or else its bare host, same as a fresh
 * bookmark's own default before anyone names it. */
export function friendlyLabel(origin: string, host: string, bookmarks: Bookmark[] = listBookmarks()): string {
  return bookmarks.find((b) => b.origin === origin)?.label ?? host
}

/** The tooltip's status line, before any latency reading is appended. */
export function statusWord(status: ConnectionStatus): string {
  switch (status) {
    case 'open':
      return t('Connected')
    case 'reconnecting':
      return t('Reconnecting…')
    case 'connecting':
      return t('Connecting…')
    default:
      return t('Offline')
  }
}

/** The health button's own `aria-label` — spoken on focus, before anyone opens the tooltip. One whole sentence per
 * state, so each is translated as a sentence rather than with an English word put into it (E11.6). */
export function indicatorLabel(label: string, status: ConnectionStatus): string {
  if (status === 'open') return t('Connection to {label}: healthy. Show details.', { label })
  if (status === 'reconnecting' || status === 'connecting') return t('Connection to {label}: reconnecting. Show details.', { label })
  return t('Connection to {label}: offline. Show details.', { label })
}

/** Whether "Manage this server…" should be a live link right now, rather than an inert, dimmed one — true only
 * once the connection is actually open. A different question from D171's gate (viewer permission, deliberately
 * left unchecked since this component can't verify it without a cross-origin fetch): this one the component
 * already has the answer to, for free, in `state.status` — so there is no reason to show an action that implies
 * the server is reachable right next to a status line saying it currently is not. */
export function canManageNow(status: ConnectionStatus): boolean {
  return status === 'open'
}

/** Where that server's settings pages are, from the current page — a plain navigation, never an in-page fetch
 * (D115: page and socket share one origin; switching servers is always a full page load). */
export function manageUrl(origin: string): string {
  return adminUrl(origin)
}
