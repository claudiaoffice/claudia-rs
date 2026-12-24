# E18.13 · A document with several files

Task #1212 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decision D3229, the mock the page "Several files"
of `design/connection-indicator.penpot`.

| Item | Where | What it is |
| --- | --- | --- |
| `read` | `crates/claudia-document-file/src/reading.rs` | Reads a document's file without writing to it or beside it |
| `several` | `crates/claudia-server/src/program/working_folder/several.rs` | Which documents are undecided, a document's files, the choice, and "Set aside" |
| `files_of`, `go_on_with` | `crates/claudia-server/src/documents/several_files.rs` | What the person is told of each file, and carrying the choice out |
| `/api/docs/{id}/files` | `crates/claudia-server/src/web/document_files.rs` | The same over HTTP |
| `useSeveralFiles` | `web/app/lib/several-files.ts` | The question before a document opens |
| `SeveralFilesDialog` | `web/app/components/start/SeveralFilesDialog.vue` | The dialog |

## Assumptions

- "In use" is the file claudia works on, also when nobody opened its document here yet. A file put into the folder is opened within
  seconds (D3225), so of files copied one long after the other the first is in use.
- The folder is called `Set aside` in every language, as a folder on the disk has one name.
- The dialog names the working folder by its last two names (`Documents/Claudia`), and says "Two files", then "3 files" and so on.
- When a window of this device shows the document, another file is refused, with the request to close the window first.
- A file that cannot be read is listed without a date.

## BITV

No deviation known: the dialog is worked by the keyboard alone, its choices and its messages have names a screen reader says, and
what is chosen is shown by the radio button, not by colour alone. It was not tried with a screen reader.

## Mutants that survive

`cargo mutants` on the changed files leaves these, each for a reason:

- `move_into`, the name taken between listing the folder and making the empty file: no test can come in between.
- `WorkingFolder::look`, `paths.len() > 1` for a document no longer followed: one with a single file is always followed.
- `WorkingFolder::see`: whether the log says that a file cannot be read.
