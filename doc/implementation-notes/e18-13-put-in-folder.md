# E18.13 · A file put into the working folder

Task #1210 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decisions D3225–D3227.

| Item | Where | What it is |
| --- | --- | --- |
| `WorkingFolder::look` | `crates/claudia-server/src/program/working_folder.rs` | What came, changed, moved and went since the last look, and which files count |
| `Documents::follow_files`, `look_again` | `crates/claudia-server/src/documents/following_files.rs` | The look every two seconds; opens, asks and opens again |
| `WindowRequest::CheckFile`, `HostEnd::FileChanged` | `crates/claudia-server/src/host/` | A document host says that its file is as it left it, or ends |
| `JsonLinesStore::file_state` | `crates/claudia-document-file/src/json_lines.rs` | Tells a file somebody changed from a failed flush |
| `file_in_time` | `crates/claudia-server/src/host/document_host/file_in_time.rs` | Makes what is kept beside the file fit it; releases dead claims |
| `keepRefreshing` | `web/app/lib/listing-refresh.ts` | The front page's list keeps up while it is seen |

## Assumptions

- Two looks at one time never happen: one waits for the other. The folder is never read while the documents or what is known
  of the files is locked.
- A rename right after claudia wrote to the file is not told from a new file, as its new length is not known yet: it settles for a
  second, and the windows connect again by themselves.
- After a panic, a document host is still started only by a window or the list, never by a look (D3081).

## Until the next tasks

- A copy made while somebody types holds their claim: the author of the copy writes on their own branch, where it does not
  count, until the first meeting (#1211).
- Of two files of one document only one is shown; the log says that there are two (#1212).
- A window whose file is taken away says only that there is no such document (#1213).
