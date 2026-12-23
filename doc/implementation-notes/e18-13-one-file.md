# E18.13 · A new document is one file

Task #1209 of E18.13, with #1185 (the text is stored as `body`) and #1126 (what a create that did not finish left). The
architecture is `doc/notes/e18-13-architecture.md`, the decisions D3220–D3224.

| Item | Where | What it is |
| --- | --- | --- |
| `WorkingFolder` | `crates/claudia-server/src/program/working_folder.rs` | The only code that lists the working folder; its lock; makes and removes claudia files |
| `file_names` | `crates/claudia-server/src/program/file_names.rs` | From a document's name to a file name every system accepts |
| `DataFolder` | `crates/claudia-server/src/program/data_folder.rs` | Holds the working folder, and pairs each claudia file with its document's folder; create, take in, undo, sweep |
| `file.toml` | `crates/claudia-server/src/program/document_folder.rs` | The name of the file this device last worked on |
| `JsonLinesStore::make`, `first_step` | `crates/claudia-document-file/src/` | Making a file under a free name; a document's id without opening the store |

## Assumptions

- `DataFolder` holds the `WorkingFolder`, where the agreed diagram had `Documents` hold both: a document's file and its folder
  are always found, made and removed together. The diagram is changed to match.
- Documents made before this are neither moved nor converted: the owner said the trial documents need not be (#1185).
- The front page still shows a document's name, not its file's.

## Mutants that survive

`cargo mutants` on the changed files leaves these, each for a reason:

- In `remove_folder` and `WorkingFolder::look`: they change only whether a line is written to the log.
- Windows' `leads_to` in `claudia-document-file/src/durable.rs`: not built on Linux, where the run was.
- `windows_channel`: looking at the folder once more than needed changes nothing for a document that is here.

## Until the next tasks

- A file put into the working folder is a document from the next start on (#1210).
- On Linux and macOS, renaming or deleting the file of an open document makes the next write fail, and the document stays
  closed until claudia is started again (#1213).
- A document whose file is gone and that is fetched again (D3220): words that an earlier, crashed opening of this device held
  stay held when that claim comes back from another device. The release for a file that goes back in time covers it (#1210).
- Of two files of one document only one is shown; the log says that there are two (#1212).
