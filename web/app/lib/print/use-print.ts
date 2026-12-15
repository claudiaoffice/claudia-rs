// What a window that prints has (D906, D918): File ▸ Print… (and its key, Ctrl+P) opens the preview in place of the document,
// and once it is open print; Esc or the arrow go back. And a new document starts in its maker's language (D915, D917).
// The same in composes and creates, so printing reads and behaves the same in both.
import { ref, type Ref } from 'vue'

export interface Printing {
  /** whether the preview is shown in place of the document */
  printing: Ref<boolean>
  /** the preview, once shown: `ref="preview"` on it */
  preview: Ref<{ print(): Promise<void> } | null>
  /** File ▸ Print…: open the preview, or print from it when it is open */
  open(): void
  /** back to the document; `then` puts the focus where it was */
  close(): void
}

/** The session of the document: while the preview is open it refuses every change (D1762). */
export interface PreviewedSession {
  openPrintPreview(): void
  closePrintPreview(): void
}

/** File ▸ Print… of a window: the preview in place of the document, and the session told while it is open. */
export function usePrint(session: PreviewedSession, then: () => void = () => {}): Printing {
  const printing = ref(false)
  const preview = ref<{ print(): Promise<void> } | null>(null)
  function open() {
    if (printing.value) return void preview.value?.print()
    session.openPrintPreview()
    printing.value = true
  }
  function close() {
    session.closePrintPreview()
    printing.value = false
    setTimeout(then)
  }
  return { printing, preview, open, close }
}
