# E18.13 · A file put into the working folder

Task #1210 of E18.13. The architecture is `doc/notes/e18-13-architecture.md`, the decisions D3225–D3227.

| Item | Where | What it is |
| --- | --- | --- |
| `WorkingFolder::look` | `crates/claudia-server/src/program/working_folder.rs` | What came, changed, moved and went since the last look, and which files count |
| `FileInFolder`, `WorkingFolder::file_in_folder` | the same | How a document's file stands: always exactly one of six ways |
| `WorkingFolder::take_to_open` | the same | Takes a document's file to open it and vouches for it, or says why not |
| `after_a_look` | `crates/claudia-server/src/documents/following_files.rs` | What is done about a document after a look |
| `Documents::follow_files`, `look_again` | `crates/claudia-server/src/documents/following_files.rs` | The look every two seconds; opens, asks and opens again |
| `WindowRequest::CheckFile`, `HostEnd::FileChanged` | `crates/claudia-server/src/host/` | A document host says that its file is as it left it, or ends |
| `WindowRequest::LeaveFile` | the same | A document host ends though its file may be as it left it: the document goes on with another file, or the person has yet to choose one (D3229) |
| `JsonLinesStore::file_state` | `crates/claudia-document-file/src/json_lines.rs` | Tells a file somebody changed from a failed flush |
| `file_in_time` | `crates/claudia-server/src/host/document_host/file_in_time.rs` | Makes what is kept beside the file fit it; releases dead claims |
| `keepRefreshing` | `web/app/lib/listing-refresh.ts` | The front page's list keeps up while it is seen |

## One place says how a file stands

The working folder alone says how a document's file stands (`FileInFolder`), and nobody outside it puts that together from single
flags (#1232). Two questions follow, each answered in one place:

- *May it be opened now?* `take_to_open`, for a window, another device and a look alike. Who asks says what the last document host
  said of the file. Only when that one found it changed must the file still be as the last look saw it: claudia itself may have
  written to it since, as the document closed.
- *What is done after a look?* `after_a_look`, from how the file stands and how the document host does. It touches neither the
  disk nor a channel.

A file that changes in its place and one out of sight for a moment are both *changing*, but only the first has a file to ask the
document host about. Both answers are tested for every way a file and a document host can stand.

## Time in the tests

How long a file has stayed the same, or been out of sight, is measured on tokio's clock. The running program's is the system's; a
test stops it (`start_paused`) and moves it on, so that no test sleeps until a file settles (#1232). The tests between two
devices over real sockets still wait.

## Assumptions

- Two looks at one time never happen: one waits for the other. The folder is never listed while the documents or what is known
  of the files is locked; whether one file is there is asked as its document is opened.
- A rename right after claudia wrote to the file is not told from a new file, as its new length is not known yet: it settles for a
  second, and the windows connect again by themselves.
- After a panic, a document host is still started only by a window or the list, never by a look (D3081).

## Mutants that survive

`cargo mutants` on the changed files leaves these in what follows the files, each for a reason:

- In `follow_files`: they change only how often the log says that the folder cannot be read.
- `ANSWERED_WITHIN` counted backwards: every question is then asked again at the next look.
- `look_before_fetching`: looking at the folder once more than needed changes nothing for a document that is here.
- `HostOpening::open`: a file that is missing is also found changed, or fails to open, and is waited for either way.
- `WorkingFolder::look` and `see`: whether the log says that a document has two files, or that a file cannot be read.
- `close`: a program that stops ends a document host whose file changed one way or the other; nothing asks how.
