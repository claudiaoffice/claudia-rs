# E18.10 · The dialog that exports a text

Slice H of `doc/notes/e18-10-build-plan.md` (Taiga #1235), on the protocol of slice G (`e18-10-export.md`). It is mock 2, boards A to C.
The decision is D3259, what happens when claudia has forgotten the file. The owner agreed to it and to all new words on 2026-12-29.

| Where, in `web/app` | What |
| --- | --- |
| `lib/export-formats.ts` | The list of formats that the device writes, by app; what is saved of each app's document |
| `lib/file-export.ts` | `useFileExport`: where the export is (`choosing`, `making`, `telling`, `saving`, `saved`), Save, Other format…, Cancel |
| `lib/protocol-4/office-files.ts` | `DeviceOfficeFiles`: `export_office`, `POST /api/exports`, `cancel_export`; the session's `officeFiles` |
| `lib/protocol-4/text-view.ts` | `allSent`: whether the device has everything typed |
| `lib/file-name.ts` | `fileNameOf`: a name that Windows, macOS and Linux accept |
| `lib/export-loss-words.ts`, `import-loss-words.ts`, `loss-lines.ts` | The words of each way over the same kinds, and how a loss becomes a line |
| `components/ui/LossReport.vue` | The list of losses, for both ways (it was `ImportReport.vue`) |
| `components/dialogs/ExportDialog.vue` | The dialog |

## How it goes

1. **Export** waits until the queue of edits is empty, then sends `export_office`. If the words can't be sent, as the device is gone or the text
   can't be loaded, there is no file: it would lack words that the window shows. She is told at once, and can try again. Cancel works meanwhile.
2. **Nothing lost:** the file is fetched, saved, and given up on the device. **Else** the list comes, and the file is fetched when Save is pressed.
3. **Cancel, Escape, "Other format…", closing** and a saved file each send `cancel_export`. While words are still being sent, `export_office` isn't sent any more. An answer that comes later changes nothing.
4. **Markdown** is written in the window, from the text it shows. It says "Saved." and nothing of losses, as it doesn't know them.

| Answer | What the dialog does |
| --- | --- |
| `export_failed`, `restarted`, the socket closed; 400 or no answer from `/api/exports` | "Something went wrong, and the file wasn't saved. Try again." |
| `export_cancelled` | Nothing: the window gave it up, and waits for no answer |
| `not_in_this_build` | "This is not in this build yet.", and the format is offered no more |
| 404 from `/api/exports` | Has it made again, once (D3259) |
| The computer can't save it (desktop) | "The file could not be saved: …", with the shell's reason |

`DocumentFrame` no longer waits for the queue when the dialog opens: with a lost device the dialog has to open too, so that Markdown can be saved.

## Trying it

1. `(cd web && npm ci && npm run build)`, then `cargo run -- --data /tmp/claudia-try`, and open the address it logs.
2. Create "Report", type something, and choose **File ▸ Manage ▸ Export…** (Ctrl+Alt+Shift+X). Press **Export**: "Report.docx" is saved.
3. **Open a File…** on the front page takes it back.
4. Type and press Ctrl+Alt+Shift+X, Tab and Enter at once: the last word is in the file.
5. Stop claudia and press Export: the dialog says that the file wasn't saved. Start it again, and Export works.
6. No text can lose anything yet. The end-to-end tests put a made-up loss into the device's answer (`DeviceSocket`).

## The next formats

- **OpenDocument text (#1234)** is one entry in `WRITTEN_BY_THE_DEVICE`; its name is in `FORMAT_WORDS`. Until then it isn't offered.
- **Sheets and slides** are entries with their app. Their workspaces then give the frame `exportFormats` instead of `serverFormats`.
- **A new kind of loss** needs its words in both tables; the compiler asks for them. An export's kinds have a name and one general sentence
  each. What helps, as in the mock ("Accept or reject them first…"), comes with the feature that brings the loss.
- **Proven** by a made-up format of slides that no build knows, which can't hold a chart: `file-export.test.ts`, "may be of a format and an
  app that this build doesn't know"; `export-dialog.test.ts`, "shows a format of another app as its entry says" and "are known to no component".

## The scenarios

`tests/e2e/devices/export-dialog/word-export.spec.ts` and `two-devices.spec.ts`, against the real program, in Firefox and Chromium. The browser
saves the file, and the test unpacks it with code of its own.

| Scenario | In the window | Only by hand |
| --- | --- | --- |
| Ana exports a text to Word | "Ana exports a text to Word, and Ben sends it back unchanged" | Word |
| The words Ana typed just now | the same name, with slow answers, so that edits are still queued; `composes-window.test.ts`, "are asked for once every edit still queued is answered" | |
| Cem is typing in the same text; each wrote while apart | the same names, on two devices | |
| Words that are easily damaged; what Ana deleted | "Words that are easily damaged, and none that Ana deleted" | Word |
| An empty text | the same name | Word |
| The file doesn't say who wrote the text | the same test looks for her name; the sentence before in "Ana exports a text to Word" | |
| The document stays as it is | the text, in "Ana exports a text to Word"; the history in Rust (slice G) | |
| Ana saves the file all the same; cancels; picks another format | "Ana saves the file all the same, …", "Ana cancels, or picks another format", with a made-up loss | |
| Ben sends the file back unchanged | in "Ana exports a text to Word, …", with the import dialog | |
| Ben corrects a word in LibreOffice | in Rust, with LibreOffice (slice G) | |
| Carla may only look | the same name | |
| Ana's device is locked | in Rust (slice G) | |
| A name that a file can't have | the same name; `file-name.test.ts` | Windows, macOS |
| The file can't be made | "The file can't be made while the device is gone, and then it can" | |
| A very long text | in Rust (slice G) | |

Besides: a forgotten file, one that can't be fetched either, and the keyboard alone.

## The file's name

The rules are those of the document's own file (D3221, `file_names.rs`), so that `Costs 1-2- draft-.docx` stands beside
`Costs 1-2- draft-.claudia`. Both have the same examples in their tests. A name keeps at most 110 bytes: with what a browser adds while it
saves, it stays below the 143 that encrypted folders on Linux allow. A document called "Report.docx" becomes "Report.docx", not "Report.docx.docx".

## Keyboard and screen reader

The focus starts in Save as; then Export, Cancel. Escape is Cancel. When the list comes it has the focus itself, and is read out: Enter pressed
twice must not save a file whose losses nobody has read. The same when the list has changed. Save is described by the list. When the file is
saved, that is a status, and the focus is on Done. A button that waits stays focused (`aria-disabled`). axe finds nothing in boards A to C, light
or dark. No BITV deviation is known; nobody has tried a real screen reader.

## What was removed, and what stayed

- **Removed for texts:** Word and OpenDocument over protocol 3, "Write paragraph descriptions as comments" (A4), the list of losses after saving, and
  "Claudia, unencrypted (JSON in a zip)" from the dialog, which no claudia device makes; it comes with #1240.
- **Stayed for sheets and slides:** `ExportFormatDialog.vue`, `export-losses.ts`, `exportOffice` and `exportClaudia` in `base-session.ts`. Nothing replaces
  them before these apps are on protocol 4; they go with protocol 3 (#1138). A text's window on protocol 3 is offered Markdown only.
- **Stayed as it is:** `DownloadDialog.vue`, which says that it is not in this build; `download.ts`, which printing uses too.

## Changed in other slices

- The import: `ImportReport.vue` is `ui/LossReport.vue` and is given its words. The dialog reads the same.
- `DeviceComposesSession.flush()` waits now. In `TextEditor.vue`, Up on the first line and Down on the last wait only where words are held back until
  they are sent (protocol 3); on a device the caret would else jump late, away from where she types on.
- No Rust was changed.

## Assumptions

- Losses are compared with their numbers: from two comments to three is another list.
- A file that was made again has the text of that moment (D3259).
- Of a file saved in a desktop window its path is shown, as before ("Saved as …").
- The words about tables and slides can't be seen yet.

## Not done

- No desktop window was tried: its own Save dialog is in unit tests only.
- The history has no line of an export (`doc/open-points.md`, the exit record).
- A PDF from the print preview is still named after the document's id (`doc/open-points.md`).
