// The object clipboard, the same in all three apps (D1229): Cut and Copy of a selected picture, and Paste of it; and
// where an app says how (creates, D1751), of any objects selected, a group with what it holds.
//
// What is held is a copy of the picture and how it was shown (its bytes, its description and its size); a paste puts it
// where the app puts any new picture (a cell, a place in the text, the slide) as an object of its own, through the app's
// own `add_image`, so that it is one step in the history and the server checks it like any import.
//
// The system clipboard is told too: it gets the picture's description as text, which is what another program makes of
// it. That text is also how a paste knows the held picture is still the thing that was copied last: if the system
// clipboard holds something else by then (text copied elsewhere), the paste is a text paste. Nothing here reads the
// page's selection; the apps say what is selected.
import { onBeforeUnmount, onMounted, shallowRef } from 'vue'
import type { ImageAsset, PictureImport } from './images'
import type { ObjectBody } from './objects'
import { translate as t } from './i18n'

/** A picture as it was when it was cut or copied. */
export interface ClippedPicture {
  /** The picture's file, base64, as `add_image` takes it. */
  data: string
  description: string
  decorative: boolean
  sourceName: string
  /** The size the object had, in its app's units; the paste keeps it where the app can. */
  w: number
  h: number
  /** The text the system clipboard was given with it. */
  marker: string
}

/** What a picture's object and asset make of a clip; `null` for any object that is not a picture, or one whose asset has
 * not arrived. */
export function clipOf(body: ObjectBody, asset: ImageAsset | undefined): ClippedPicture | null {
  if (body.kind !== 'image' || !asset) return null
  const description = body.description || body.imported?.alt || ''
  return {
    data: asset.data,
    description,
    decorative: body.decorative,
    sourceName: body.imported?.source_name ?? '',
    w: body.w,
    h: body.h,
    marker: description || t('Picture'),
  }
}

/** The import a paste hands to the app's `add_image` (never from a file, so there is no path). */
export function pictureOf(clip: ClippedPicture): PictureImport {
  return { data: clip.data, alt: clip.decorative ? '' : clip.description, sourceName: clip.sourceName, sourcePath: null, decorative: clip.decorative }
}

/** One object as it was cut or copied, as the document held it, and what it holds if it is a group: every level,
 *  each group before its members, front first. */
export interface ClippedTree {
  object: ObjectBody
  members: ObjectBody[]
}

/** Objects as they were when they were cut or copied (D1751): each as the server sent it, a group with what it holds,
 * front first; pasted, they are new objects with names of their own. */
export interface ClippedObjects {
  objects: ClippedTree[]
  /** The text the system clipboard was given with them. */
  marker: string
}

/** What is held: a picture, or objects (D1751); never both. */
type Held = { kind: 'picture'; clip: ClippedPicture } | { kind: 'objects'; clip: ClippedObjects }
const held = shallowRef<Held | null>(null)

/** What is held, if the system clipboard still holds what it was given with it (`text`: what the clipboard says). */
const heldNow = (text: string | null | undefined) => (held.value && text === held.value.clip.marker ? held.value : null)
/** The picture held, if the system clipboard still holds what it was given with it. */
export function heldFor(text: string | null | undefined): ClippedPicture | null {
  const now = heldNow(text)
  return now?.kind === 'picture' ? now.clip : null
}
/** The objects held, if the system clipboard still holds what it was given with them. */
export function heldObjectsFor(text: string | null | undefined): ClippedObjects | null {
  const now = heldNow(text)
  return now?.kind === 'objects' ? now.clip : null
}
export const hold = (clip: ClippedPicture) => void (held.value = { kind: 'picture', clip })
export const holdObjects = (clip: ClippedObjects) => void (held.value = { kind: 'objects', clip })
export const drop = () => void (held.value = null)
/** Whether a picture or objects are held at all (a menu may offer Paste). */
export const holding = () => held.value !== null

/** What an app says to the clipboard: the one picture selected, how it is put somewhere new, and how it is taken away. */
export interface ClipboardHost {
  selected(): { id: string; body: ObjectBody; asset: ImageAsset | undefined } | null
  readonly(): boolean
  remove(id: string): Promise<unknown>
  /** Put the picture where the app puts a new one; it is selected there. */
  add(clip: ClippedPicture): Promise<unknown>
  /** Any objects selected, as a paste needs them (D1751); absent where the app copies pictures only. */
  objects?(): ClippedObjects | null
  /** Take the selected objects away (a cut). */
  removeObjects?(): Promise<unknown>
  /** Put copied objects in front of everything; they are selected there. */
  addObjects?(clip: ClippedObjects): Promise<unknown>
}

/** Whether the person has text selected, in a field or on the page: then Cut and Copy are about that text. */
export function textIsSelected(doc: Document = document): boolean {
  const active = doc.activeElement as (HTMLInputElement | HTMLTextAreaElement) | null
  if (active && (active.tagName === 'INPUT' || active.tagName === 'TEXTAREA') && active.selectionStart !== active.selectionEnd) return true
  const selection = doc.getSelection?.()
  return !!selection && !selection.isCollapsed
}

/** Cut, Copy and Paste of the selected picture, as plain functions (the menus call them; `useObjectClipboard` hands the
 * keys to them). */
export function objectClipboard(host: ClipboardHost) {
  const chosenPicture = () => {
    const chosen = host.selected()
    const clip = chosen && clipOf(chosen.body, chosen.asset)
    return chosen && clip ? { id: chosen.id, clip } : null
  }
  async function toSystem(clip: { marker: string }) {
    try {
      await navigator.clipboard.writeText(clip.marker)
    } catch {
      /* no permission or no secure context: the held picture is still pasted by the keys of this window */
    }
  }

  /** Copy the selected picture, else the objects selected where the app copies any; `false` if there is nothing. */
  function copy(): boolean {
    const chosen = chosenPicture()
    if (chosen) {
      hold(chosen.clip)
      void toSystem(chosen.clip)
      return true
    }
    const objects = host.objects?.()
    if (!objects) return false
    holdObjects(objects)
    void toSystem(objects)
    return true
  }
  /** Cut: copy, then take it away (one step in the history). */
  async function cut(): Promise<boolean> {
    const chosen = chosenPicture()
    if (host.readonly() || !copy()) return false
    await (chosen ? host.remove(chosen.id) : host.removeObjects?.())
    return true
  }
  /** Paste the held picture if it is still what was copied last (`text`: what the system clipboard says, or read now). */
  async function paste(text?: string): Promise<boolean> {
    if (host.readonly()) return false
    let said = text
    if (said === undefined) {
      try {
        said = await navigator.clipboard.readText()
      } catch {
        said = held.value?.clip.marker // no permission to read: this window's own last copy stands
      }
    }
    const clip = heldFor(said)
    if (clip) {
      await host.add(clip)
      return true
    }
    const objects = heldObjectsFor(said)
    if (!objects || !host.addObjects) return false
    await host.addObjects(objects)
    return true
  }

  /** The browser's own copy or cut event (Ctrl+C, Ctrl+X): a picture selected and no text selected is this clipboard's. */
  function onCopyEvent(event: ClipboardEvent, cutting: boolean, textSelected: boolean) {
    if (textSelected) return drop() // text was copied: no object is what was copied last
    const chosen = chosenPicture()
    const objects = chosen ? null : (host.objects?.() ?? null)
    if (!chosen && !objects) return drop()
    event.preventDefault()
    event.stopPropagation()
    if (chosen) hold(chosen.clip)
    else holdObjects(objects!)
    event.clipboardData?.setData('text/plain', chosen ? chosen.clip.marker : objects!.marker)
    if (!cutting || host.readonly()) return
    void (chosen ? host.remove(chosen.id) : host.removeObjects?.())
  }
  /** The browser's own paste event: what is held if the clipboard still says it, else the text paste goes on. */
  function onPasteEvent(event: ClipboardEvent) {
    const said = event.clipboardData?.getData('text/plain')
    const clip = heldFor(said)
    const objects = clip ? null : heldObjectsFor(said)
    if ((!clip && !(objects && host.addObjects)) || host.readonly()) return
    event.preventDefault()
    event.stopPropagation() // the text paste of the page must not run as well
    void (clip ? host.add(clip) : host.addObjects!(objects!))
  }
  return { copy, cut, paste, onCopyEvent, onPasteEvent }
}

/** The same for a window: the three browser events are listened to while the component is mounted. */
export function useObjectClipboard(host: ClipboardHost) {
  const clipboard = objectClipboard(host)
  const copying = (event: Event) => clipboard.onCopyEvent(event as ClipboardEvent, false, textIsSelected())
  const cutting = (event: Event) => clipboard.onCopyEvent(event as ClipboardEvent, true, textIsSelected())
  const pasting = (event: Event) => clipboard.onPasteEvent(event as ClipboardEvent)
  onMounted(() => {
    // in the capture phase, so that the page's own copy and paste do not take the event first
    document.addEventListener('copy', copying, true)
    document.addEventListener('cut', cutting, true)
    document.addEventListener('paste', pasting, true)
  })
  onBeforeUnmount(() => {
    document.removeEventListener('copy', copying, true)
    document.removeEventListener('cut', cutting, true)
    document.removeEventListener('paste', pasting, true)
  })
  return clipboard
}
