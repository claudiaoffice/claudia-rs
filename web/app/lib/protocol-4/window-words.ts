// The words a composes window on a device shows about its links (Taiga #1048): to its own device, and the device's to
// the others. The sentences are the owner's scenarios' (`doc/specs/p2p-cut/two-devices.feature`); how they look has no
// mock yet, so the window shows them in the plainest existing style. Kept apart from the component so they are tested.
import { translate as t } from '../i18n'
import type { AlsoWrote, OtherDevicesState } from './other-devices'
import type { WindowStatus } from './device-link'
import type { TextNote } from './text-note'
import type { MarkUser } from './window-marks'
import type { StepNote } from './pending-steps'

/** The bar while the device is connected to no other device (D3164). */
export function notConnectedBar(): string {
  return t('Not connected to other devices: what you write is kept and shared when they are back')
}

/** The bar while the window has lost its own device and connects again by itself (skeleton §2.7). */
export function lostDeviceBar(): string {
  return t('The connection to your device was lost. Connecting again… you can type again once it is back.')
}

/** The note that someone else also wrote while the devices were apart (Q7). The scenarios say "his" or "her"; a name
 *  does not tell which, so the window says "their" (an open question for the owner). Somebody who wrote on another
 *  device of their own is told so (the owner, 2026-12-27). Who removed the last place that has the document is told that
 *  both texts came together (the owner, 2026-12-28, D3218). */
export function alsoWroteNote(note: AlsoWrote): string {
  if (note.together) {
    if (note.own) return t('You also wrote in this document on another device while you didn’t share it. Both texts are together in it now.')
    return t('{name} also wrote in this document while you didn’t share it. Both texts are together in it now.', { name: note.name })
  }
  if (note.own) return t('You also wrote on another device while you were apart, merging that work from its branch into yours becomes possible later')
  return t('{name} also wrote while you were apart, merging their work from their branch into yours becomes possible later', { name: note.name })
}

/** A person's name as the window shows it: a device whose author has given no name sends an empty one, which would
 *  leave an empty line in the list. */
export function personName(user: string): string {
  return user || t('Someone without a name')
}

/** The author of a line of the history: `user` null is someone whose name is not known here (D3130). */
export function authorName(user: string | null): string {
  return user === null ? t('Someone on another device') : personName(user)
}

/** This window's own person, as the list shows it. */
export function myName(user: string): string {
  return user ? t('{user} (you)', { user }) : t('You')
}

/** What the connection indicator says: the window's own link first, then the device's to the others. */
export function indicatorWords(status: WindowStatus, devices: OtherDevicesState): string {
  if (status === 'connecting') return t('Connecting to your device…')
  if (status === 'reconnecting') return t('Connecting to your device again…')
  if (status === 'closed') return t('Not connected to your device')
  if (devices.connected) return t('Connected to other devices')
  if (devices.apart) return t('Not connected to other devices')
  return t('Connected to your device') // a device that has not met another
}

/** What the window says next to its caret about the text (Taiga #1055): who holds the words where typing was refused
 *  (`one-device.feature`: this device's author in another window, read from `own` alone, D3107), or that the text was
 *  loaded again. */
export function textNoteWords(note: TextNote): string {
  switch (note.kind) {
    case 'held':
      if (note.own) return t('You are typing here in another window')
      return note.user === null ? t('Someone on another device is typing here') : t('{name} is typing here', { name: personName(note.user) })
    case 'waits_for_keys':
      return t('You can’t type yet. Someone who can edit this document has to be online first, so that nobody with an old code can read what you write.')
    case 'reloaded':
      return t('Your device and this window disagreed about the text, so it was loaded again: what you typed last may be missing.')
    case 'dropped':
      return t('The connection to your device was lost before it took what you typed last, so that may be missing.')
    case 'stuck':
      return t('The text could not be loaded. Reload the page.')
  }
}

/** The name on someone's caret in the text (D3134: always shown with their name); the device's own other window
 *  is "you, in another window", as the notes say it (D3134). A look that needs the owner's eye: no scenario names this caret. */
export function caretName(by: MarkUser): string {
  if (by.kind === 'own') return t('You, in another window')
  return by.user === null ? t('Someone on another device') : personName(by.user)
}

/** What held words are marked as: "held by Ana", or the owner's words for one's own other window, "held by her in
 *  another window" (D3134; a wording the owner may revisit, as the window speaks to her). */
export function heldByWords(by: MarkUser): string {
  if (by.kind === 'own') return t('Held by her in another window')
  return by.user === null ? t('Held by someone on another device') : t('Held by {name}', { name: personName(by.user) })
}

/** What words in someone else's selection are described as, said as held words are, as a cue that is not colour. */
export function selectedByWords(by: MarkUser): string {
  if (by.kind === 'own') return t('Selected by her in another window')
  return by.user === null ? t('Selected by someone on another device') : t('Selected by {name}', { name: personName(by.user) })
}

/** What the words of a pending step are described as: whose words they wait for (D3134). */
export function pendingWordsFor(by: MarkUser): string {
  if (by.kind === 'own' || by.user !== null) return t("Waiting for {name}'s words", { name: caretName(by) })
  return t('Waiting for words held on another device')
}

/** The note on a step that waits behind someone's words, or waited and went in (two-devices.feature); `user` null is
 *  someone on another device the device does not know by name. */
export function stepNoteWords(note: StepNote): string {
  const name = note.user === null ? null : personName(note.user)
  switch (note.kind) {
    case 'waiting':
      return name === null ? t('Your words wait for words held on another device') : t("Your words wait for {name}'s", { name })
    case 'released':
      return name === null ? t('Your words waited and are in the text now') : t("Your words waited for {name}'s and are in the text now", { name })
    case 'other_waited':
      return name === null ? t('Words from another device waited for yours and are in the text now') : t("{name}'s words waited for yours and are in the text now", { name })
  }
}

/** A lock in the list of who is here: someone's, or this device's other window's (`own`, D3107). */
export function lockWords(lock: { user: string | null; own: boolean }): string {
  if (lock.own) return t('You have a lock on part of the text in another window')
  return lock.user === null ? t('Someone on another device has a lock on part of the text') : t('{user} has a lock on part of the text', { user: personName(lock.user) })
}
