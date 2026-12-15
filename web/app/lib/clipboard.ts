/**
 * Edit ▸ Copy / Cut / Paste / Paste as plain text, callable from a menu click rather than a native keyboard shortcut.
 *
 * The browser already gives Ctrl+C/X/V to whatever has focus for free — that's why `HelpDialog`'s old key table could
 * say "also from and to other programs" without any code behind it. A *menu item* is different: the thing with the
 * selection (a paragraph in composes, a cell in computes) is not the menu, so by the time an item's `action` runs,
 * `document.activeElement` must still be that element, not the menu button. That's `MenuBar.vue`'s job (it keeps
 * focus on the bar across a click), not this file's — this file only has to work once it's handed the right element.
 *
 * `execCommand` is deprecated but still the only cross-browser way to make Copy/Cut honour an arbitrary selection
 * (a run of table cells, say) the way the native shortcut does; the async Clipboard API has no "cut" and its
 * "copy" only takes an explicit string, which would mean re-deriving the selection ourselves. For *paste*, the async
 * Clipboard API is used instead — `execCommand('paste')` is blocked in every current browser — which is also what
 * makes "paste as plain text" possible at all: the clipboard's own formatting never enters the page.
 */
import { translate as t } from './i18n'
import { hintOf } from './shortcuts'

/** The parts of an editable surface this module needs — an `HTMLInputElement`/`HTMLTextAreaElement` satisfies it
 * as-is; a contenteditable element can be adapted to it (see `pasteAsPlainText`). Kept narrow and structural so the
 * text-splicing logic below is testable with a plain fake, no DOM required. */
export interface PlainTextField {
  value: string
  selectionStart: number | null
  selectionEnd: number | null
  setRangeText(text: string, start?: number, end?: number, mode?: 'select' | 'end'): void
}

/** True for the two native form controls that carry their own selection range and can splice text directly —
 * everything else (a contenteditable paragraph) needs `execCommand('insertText', …)` instead, below. */
export function isPlainTextField(el: unknown): el is PlainTextField {
  const tag = (el as { tagName?: string } | null)?.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA'
}

/** Replaces the current selection in an `<input>`/`<textarea>`-shaped field with `text`, leaving the caret after it.
 * Pure and synchronous — no clipboard, no DOM beyond what `field` itself exposes — so a fake satisfying
 * `PlainTextField` is enough to test it. */
export function spliceSelection(field: PlainTextField, text: string): void {
  const start = field.selectionStart ?? field.value.length
  const end = field.selectionEnd ?? field.value.length
  field.setRangeText(text, start, end, 'end')
}

/** Best-effort clipboard write for Copy/Cut: relies on the current DOM selection, so it only does anything useful
 * when something is actually selected in `document`. Returns false rather than throwing when the browser refuses
 * (an insecure context, a permissions policy) — callers already treat a menu action as fire-and-forget. */
export function copySelection(doc: Document = document): boolean {
  try {
    return doc.execCommand('copy')
  } catch {
    return false
  }
}

export function cutSelection(doc: Document = document): boolean {
  try {
    return doc.execCommand('cut')
  } catch {
    return false
  }
}

/** The clipboard as this module uses it: `navigator.clipboard`, which a page on plain HTTP does not have at all. */
type ClipboardLike = { readText?: () => Promise<string>; writeText?: (text: string) => Promise<void> } | undefined
const theClipboard = (): ClipboardLike => (typeof navigator === 'undefined' ? undefined : navigator.clipboard)

/** What reading the clipboard gave: its text, or why there was none (UX-142). `unavailable`: the browser has no
 * clipboard to read for this page (plain HTTP on a LAN, an old browser); `refused`: it has one and said no. */
export type ClipboardRead = { text: string } | { refused: 'unavailable' | 'refused' }

/** Read the clipboard as plain text, saying why when it cannot: an Edit ▸ Paste that did nothing, with nothing to say
 * why, was the bug (only Ctrl+V reaches the clipboard then). */
export async function readClipboardText(clipboard: ClipboardLike = theClipboard()): Promise<ClipboardRead> {
  if (!clipboard?.readText) return { refused: 'unavailable' }
  try {
    return { text: await clipboard.readText() }
  } catch {
    return { refused: 'refused' }
  }
}

/** Put `text` on the clipboard: true once the browser took it, false where it has no clipboard or refused. "Copied" is
 * said only after true (UX-142: it was said before the write, whatever happened). */
export async function writeClipboardText(text: string, clipboard: ClipboardLike = theClipboard()): Promise<boolean> {
  if (!clipboard?.writeText) return false
  try {
    await clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

/** What "Paste as plain text" did: `pasted`; `empty` (nothing textual on the clipboard) and `nowhere` (no field has the
 * caret) are quiet, as a native paste that finds nothing; `refused` is told to the person. */
export type PlainPaste = 'pasted' | 'empty' | 'nowhere' | 'refused'

/** Reads the clipboard as plain text and inserts it at the current selection of `el`, with no formatting carried
 * over — the point of "Paste as plain text" as distinct from the native Ctrl+V. */
export async function pasteAsPlainText(el: Element | null, doc: Document = document): Promise<PlainPaste> {
  const read = await readClipboardText()
  if ('refused' in read) return 'refused'
  const text = read.text
  if (!text) return 'empty'

  if (isPlainTextField(el)) {
    spliceSelection(el, text)
    return 'pasted'
  }
  if (el instanceof HTMLElement && el.isContentEditable) {
    try {
      return doc.execCommand('insertText', false, text) ? 'pasted' : 'nowhere'
    } catch {
      return 'nowhere'
    }
  }
  return 'nowhere'
}

/** Tell the person, through `notice` (a session's), that the browser would not let Edit ▸ Paste read the clipboard,
 * and what does work: the browser's own paste key. */
export function pasteRefusedNotice(notice: (text: string, kind: 'warning') => void): void {
  notice(t('Your browser lets only {keys} paste here.', { keys: hintOf('edit.paste') ?? 'Ctrl+V' }), 'warning')
}
