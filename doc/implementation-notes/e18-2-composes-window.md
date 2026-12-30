# E18.2 · The real composes window on a device

The second of three slices of E18.2 (`doc/notes/e18-2-architecture.md`; scenarios in
`doc/specs/e18-2/typing-with-history.feature`). A text on a claudia device opens in the composes window as designed. The bare
window of Taiga #1048 is gone. The history is the third slice.

| Item | Where (`web/app/`) | What it is |
| --- | --- | --- |
| `ComposesWindowSession`, `DocumentWindowSession` | `lib/window-session.ts` | What the components ask of a session (D3089) |
| `TextState`, `BaseState`, `OthersInText`, `TextNotes` | `lib/window-state.ts` | What they draw; moved out of the protocol 3 sessions |
| `DeviceComposesSession` | `lib/protocol-4/device-composes-session.ts` | Implements the interface; `device` is what its features keep, `state` what the window draws |
| `composesWindowState` | `lib/protocol-4/composes-window-state.ts` | Computes the second from the first |
| `NOT_BUILT_COMMANDS`, `SILENT_READS` | `lib/protocol-4/not-built.ts`, `composes-not-built.ts` | What is not built (D3108); since E18.15 split into every window's and composes' own (`e18-15-shared-window.md`) |
| `sayingNotBuilt` | `lib/menus/window-handlers.ts` | Replaces the handlers of menu entries that are not built |
| `ParagraphPlaces` | `lib/protocol-4/paragraph-places.ts` | Places in the editor to drawn characters and back; paragraph keys that outlive renaming |
| `editorMarks` | `lib/protocol-4/editor-marks.ts` | What others do, in places of the editor (D3134) |
| `TextNotes.vue` | `components/text/` | The strip with the notes, above the footer |

## How it works

- **The caret** is kept in `TextView`. The editor gives it with `select(mark, caret)`, which does nothing when it is
  unchanged, so that a note stays. The other windows and devices are told where it is once it has rested for 150 ms.
- **A preview over the caret.** The page cannot show a caret inside words that a preview covers, so it stands beside the
  preview. The editor remembers the place the page reads there (`standIn`) and does not take it for a move of hers.
  Without this, her caret jumped to the start of the paragraph when the other window stopped typing.
- **A new paragraph** has a key of the window's own, which stays when the device gives it its id. The editor's nodes, and
  with them the caret, stay too.
- **U+FFFC** stands for a reference or an object in the drawn text, so it is taken out of typed and pasted text.
- **Ctrl+Backspace and Ctrl+Delete** take a word, or a run of signs, with the spaces between it and the caret.
- **A key that moves the caret, or the mouse, ends the stand-in:** from then on what the page reads is hers.
- **Composed letters** (dead keys, input methods). The caret is read as the composition starts, and the page's caret counts
  again only once the text is drawn afresh after it, which also gives the text the keyboard back. Before, "é" inside a word
  went one place too far, and the next key was lost.
- **Long texts.** A paste makes one edit per line and break and draws once. Several unsent edits are applied over a linked
  text (`LinkedText`), and what is drawn is not made reactive character by character. Measured in Chromium on 2026-12-23
  with paragraphs of 450 characters: pasting 200 of them takes about 0.4 to 0.7 s (27 s before), and a key in a text of 250
  such paragraphs about 20 ms. In 650 of them a key takes about 90 ms, and pasting 400 at once 2 to 4 s.
- **File ▸ Open…** inside a device's text opens on the device too (`onDevice` of `OpenDialog`).

## Assumptions and limits

- Each pasted line and break is sent as a request of its own, one after the other, so a long paste is on its way for a while.
- There is one style, body text. Every paragraph has it.
- Undo is offered and says that it is not in this build yet.
- The preview's own text is read-only: a click goes to the nearer end of the words it replaces.
- A preview that covers several paragraphs hides only the words of the first, as before.
- The notes' strip has no mock (`design/README.md`).
