# E18.13 · The file of an open document goes away

Task #1213 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decision D3230, the mock the page "Lost file" of
`design/connection-indicator.penpot`.

| Item | Where | What it is |
| --- | --- | --- |
| `JsonLinesStore::file_at`, `FileAt` | `crates/claudia-document-file/src/json_lines.rs` | What is at a path, seen from the store's own open file |
| `leads_to` | `crates/claudia-document-file/src/durable.rs` | Whether a path leads to an open file, on Windows too |
| `why_its_file_left` | `crates/claudia-server/src/host/document_host.rs` | Gone, replaced or renamed: what the windows are told |
| `Close::FileReplaced` | `crates/claudia-server/src/window/close.rs` | The close code 4514 |
| `DeviceLink` | `web/app/lib/protocol-4/device-link.ts` | Keeps what became of the file, and connects again when the person asks for the new one |
| `lost-file.ts` | `web/app/lib/lost-file.ts` | The words, and whether the new file opens |
| `LostFileScreen` | `web/app/components/document/LostFileScreen.vue` | The screen |

## Assumptions

- A file another program wrote in counts as replaced, as claudia cannot tell what was changed.
- A file replaced by one with the same content counts as replaced too.
- *Copy the text* copies plain text, a line for each paragraph, without the history.
- When the document has several files after its own was replaced, *Open the new file* is not offered: the question which one to go on
  with comes from the front page (D3229).
- As the new file opens, the bar says for a moment that the connection was lost and is made again.

## Dependency

`winapi-util` 0.1.11, for Windows only: which file a name leads to. The standard library's `file_index` is not stable, and calling
Windows directly needs `unsafe`, which the workspace forbids. It is maintained (BurntSushi), licensed MIT or Unlicense, and needs
only `windows-sys`, which the workspace already locks.

## BITV

No deviation known. The screen takes the focus, has a name and a description a screen reader says, and says aloud that the text was
copied. As with the screen it stands in for, Tab can still reach the window behind it. It was not tried with a screen reader.

## Mutants that survive

`cargo mutants` on the changed code leaves only those in Windows' `leads_to` (`claudia-document-file/src/durable.rs`), which is not
built on Linux, where the run was. The store's and the documents' tests of a replaced file run it on Windows in CI.
