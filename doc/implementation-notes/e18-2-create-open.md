# E18.2 · Creating and opening a document

Task #1046 of the first P2P cut, after the design skeleton (`doc/notes/p2p-cut-design-skeleton.md`, §2.8, §3.1,
§3.6) and the document host of #1043 (`e18-2-document-host.md`). A document is created on one device, in a document
host of its own that stays open until the program stops (D3091); it opens again after the program stops and starts,
under the same id and with what its file holds; and a window that attaches is told what is there.

**The owner's answer on the id's form, 2026-12-19** (Taiga #1046, asked in this task's session, the options A–D of
D3110): **"B: hex-dash (Recommended)"**. A document's id is its creating step's dot, `3f9a0c1d2e4b5a69-1`: 16 lowercase
hexadecimal digits of the opening, `-`, the counter in lowercase hexadecimal, one string for each dot. D3110 records
it, current, and supersedes D3086 in part; D3111–D3114 are undecided until the owner agrees their text.

| Item | Where | What it is |
| --- | --- | --- |
| `DocumentId` | `program::document_id` | The creating step's dot; `Display` and `FromStr` are the one writer and the one parser (D3110) |
| `DataFolder::check_document_id` | `program` | Now the strict parse: every `&str` entry point (`attach_window`, `connection`, `program_run_id`, the debug route) refuses another form; gone with #1127, which parses ids at the edges only (`e18-2-typed-document-ids.md`) |
| `DataFolder::create_document`, `DocumentFolder::create` | `program` | The new document's folder, made with an exclusive create, its author drawn, for the creating opening (crate-private) |
| `Documents::create` | `documents::creating` | Draws the id, starts the document host that creates the document, attaches the window that asked (D3112) |
| `DocumentHost::create` | `host::document_host::creating` | The creating step: the first paragraph break of `text` (D3111) |
| `creating::text` | `host::document_host::creating` | The key of the compose's text, in one place (D3111) |
| `Welcome`, `PresentAuthor`, `TextLock` | `host` | The welcome, in `Attached` and `AttachedWindow::welcome()` (D3113) |
| `AttachedWindow::document` | `host` | The document's id, filled by `documents` |
| `Documents::with_clock`, `with_draws` | `documents::creating` | When documents are created and which openings create them, for tests; the system's clock and random numbers otherwise |
| `Error::OtherDocument` | `error` | A file whose creating step is not the folder's id (D3112) |
| `Error::UnfinishedDocument` | `error` | A folder a create left halfway: no step, and the id's opening on its list (D3112) |

## How it works

- **Creating** (D3112). `Documents::create` draws an opening id, whose first dot `(opening, 1)` will be the creating
  step's, so the id is known first; an id whose document host has not ended is drawn again. Under the documents'
  lock, refused once the program stops, it starts a document
  host whose opening (`HostOpening::Create`) makes the folder with `create_dir`, which fails if it exists, opens it
  with `DocumentHost::open` as any document (D3090), and calls `DocumentHost::create`. The window is then attached by
  the same path as for any document, but a document host that ended before it answered is not started again: after a
  panic as it creates, the folder may hold the store's first line and no creating step, which an open would serve as
  a document (`Error::DocumentHostEnded`); if the stop ended it, the answer is `Error::Stopping`. When creating fails, the folder just made is removed, also when the author
  file cannot be written; one the call did not make is never touched.
- **Opening.** Unchanged from #1043, but `DocumentHost::open` now refuses a file whose creating step is not the dot
  its folder is named after (`named_by_its_folder`), and takes the opening off the list again. It also refuses a
  file with no step whose folder lists the id's opening, other than this one, as not closed cleanly: a create that did
  not finish (`Error::UnfinishedDocument`), left by a crash, a panic or a removal that failed. A folder opened by no
  id, as `DocumentFolder::open` on a path, and any other file with no creating step, as a first replica's, pass.
- **The welcome** (D3113). `DocumentHost::attach` adds `welcome()`: the paragraphs of `text` from
  `Replica::author_branch_view(Main, author)` (D3075) through `claudia_composes::paragraphs` (D3124); the device's
  author with every window attached; every claim on main from `Replica::claims`; `connected: false`.
- **Strict ids.** The tests' documents are named by ids: "letter" by the creating step the tests' other device makes
  (opening 77, `000000000000004d-1`), so that a test that restarts finds the name and the file agree. The end-to-end
  seed `greeting` stays in `tests/fixtures/documents/greeting/` and is copied under its id, `0000000000000a7a-1`.

## Assumptions

- The creating step's time is the wall clock in whole seconds (D3022). The tests set their own clock
  (`Documents::with_clock`) and assert the exact time; the default, `wall_seconds`, is excluded from mutants, as no
  test reads the system clock (coding standards §2).
- A create racing the program's stop may make the document and still answer `Error::Stopping`: the document is whole
  and opens at the next start, but the window was not told its id.
- After a panic as it creates, or a removal that failed, the folder stays, and is refused as a create that did not
  finish until it is swept (the sweep rule of D3112; a Taiga item).
- A failed create leaves its id in `documents`' map, refused until the restart, as any document that could not be
  opened (D3093). Nobody was told the id, so nothing asks for it.
- A crash between the store's first line and the creating step leaves a folder with an empty file: `document_ids`
  lists it and `open_all` tries it, and opening refuses it, every start, until it is swept.
- Any other document with no creating step is welcomed, with no paragraphs. A first replica welcomes its windows only when
  caught up, which #1062 decides.
- `has_document` looks for the file: with stores in memory (`Documents::with_stores`), a created document has none, so
  a document host that panics after creating it is not started again. Only the tests use such stores.
- `Documents` still keys documents by the id's string, and its entry points take `&str`: the string is canonical, so
  it keys exactly as `DocumentId` would. Moving to `&DocumentId` is a small change, left until the parallel tasks in
  `documents.rs` (#1044, #1059) have landed.
- The welcome's `locks` holds this opening's own claims too: to a window that has just attached, they are another
  window's lock sessions (D3120). #1047 tells them apart.

## For the tasks beside and after this one

- **#1059:** the hello names the document by the creating step's dot (D3161). The id holds the whole dot, so the
  hello can carry the dot in its binary form and the program write it out again: `DocumentId::of_creating_step` and
  `creating_step` convert. A step received into an empty store is not checked against the id: a first replica (#1062)
  should refuse a creating step whose dot is not the id it asked for, as opening does. `program_run_id(id)` makes an
  entry for any well-formed id, so a remote hello can grow the map; it should check that the document is here first.
- **#1042, #1048:** the window's URL may lowercase what a person typed, and redirect to the canonical id (D3114,
  undecided). The owner changed D3114 on 2026-12-19: capitals are refused, with no lowercasing; #1127 tests it.
- **#1053:** `Welcome::paragraphs` stands in for the skeleton's `text: ShownText`.
- **#1044:** the text's key is `creating::text()`; #1044's `TEXT` constant can use it.

## Tests

- `tests/document_id.rs`: the form, reading back, and every other string refused (must not break).
- `tests/create_and_open.rs`: a document created holds its first paragraph break under its id; created, stopped,
  typed into while stopped, and opened again with the same id and text (must not break); a second window on an open
  document is told the text and both windows; the locks on the text; a create that did not finish is refused at the
  next start (must not break), while an empty file no create left opens; a new document never takes an open one's
  id; a create the stop overtakes answers `Stopping`; a folder renamed is refused and its opening taken
  off the list; a create that fails leaves no folder; no create once the program stops.
- `tests/failing_stores/creating.rs`: a document host that panics as it creates is not started again, and the folder it left
  is refused in the same run; a creating step that is not stored leaves no folder; on Unix, a failed create whose
  folder could not be removed is refused at the next start.
- `program/document_folder.rs`: a folder whose author cannot be drawn is not left made.
