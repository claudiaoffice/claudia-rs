# E18.10 · A window's text becomes a Word file

Slice G of `doc/notes/e18-10-build-plan.md` (Taiga #1235), the way back to `e18-10-device.md`, over the mapping (`e18-10-mapping.md`). The
decisions are D3256 (how a window asks, and the limits) and D3258 (what is in the file), both agreed by the owner on 2026-12-28.

| Where | What |
| --- | --- |
| `claudia-protocol`, `exports.rs` | `export_office`, `cancel_export`, `FileToSave`, `FetchFile`; `ErrorCode::ExportFailed`, `ExportCancelled` |
| …, `office_files.rs` | `FileFormat`, `Loss`, `LossKind`, `LossEffect`: one form for import and export |
| `claudia-server`, `host/document_host/text_to_export.rs` | The text as one window shows it, others' typing laid over it |
| … `exports.rs` | `ExportLimits`; makes a file on a thread of its own, and holds it |
| … `window/exporting.rs` | The export of one window: one at a time, answered when it is made, gone with the window |
| … `web/exports.rs` | The route that gives the file |
| … `office_files/` | `formats`: the one list of formats, for both ways. `to_protocol`: losses and formats on the wire. `made_up_slides`: the format the tests add |
| … `held_by_token.rs` | What is held for whoever has its token: imports and exports |
| `claudia-composes-office`, `tests/libreoffice.rs` | LibreOffice reads what was written |

**What happens.** The window's task asks the document host for the text, which answers in one pass over what it keeps for that window. A
thread for blocking work writes the file. The window's task goes on with other requests and events, and answers `export_office` when
the thread is done. The file is held by that task, so whatever ends the task ends the file.

## For slice H

1. **Send what is still being typed.** Edits go out one at a time, and `export_office` must come after the last of them.
   `DeviceComposesSession.flush()` returns at once today: it has to wait until the text view's queue is empty.
2. **Ask,** on the window's socket. Other requests can be answered before this one; `WindowSocket.request` copes with that.

```json
{"id": 7, "method": "export_office", "params": {"format": "docx"}}
{"id": 7, "ok": true, "result": {"export": "5b1f…", "format": "docx", "size": 4238, "losses": []}}
```

   With losses, as in mock 2, B: `"losses": [{"kind": "comment", "effect": "gone", "count": 2, "details": []}]`. They come in the mock's order.
3. **Fetch the file,** at once when `losses` is empty, else when Save is pressed. `saveBlob` in `lib/download.ts` takes the answer's blob:

```js
const answer = await fetch(`${origin}/api/exports`, { method: 'POST', body: JSON.stringify({ export: told.export }) })
if (answer.ok) await saveBlob('Report.docx', await answer.blob())
```

4. **Give it up** with `cancel_export {}`: on Cancel, on "Other format…", and once the file is saved. Another `export_office` does it too. When the
   window closes nothing is needed.

| Answer | What to do |
| --- | --- |
| `export_failed` | Say that the file wasn't saved, and let her try again |
| `export_cancelled` | Nothing: the window gave it up itself |
| `not_in_this_build` | Don't offer the format: today only `docx` |
| `restarted`, or the socket closed (`closed`) | As `export_failed`; the window connects again by itself |
| 404 from `/api/exports` | The file is forgotten, after half an hour or for newer ones. Ask again; if the losses are others, show them |
| 400 from `/api/exports` | A mistake of the page |

The device doesn't know what the file will be called: name and ending are the window's. `lossLine` in `import-loss-words.ts` has the words for
an import ("won't come along"); an export needs a table of its own with the same types. No loss can come up with Word yet.

## Trying it without the dialog

1. `cargo run -- --data /tmp/claudia-try`, open the address it logs, create a document and type something in it.
2. In the browser's console on that page. The second window sees what the first one shows, unfinished typing too:

```js
const { documents } = await (await fetch('/api/docs')).json()
const id = documents[0].id // the only one in this folder
const socket = new WebSocket(`ws://${location.host}/api/docs/${id}/ws`)
const ask = (id, method, params) => socket.send(JSON.stringify({ id, method, params }))
socket.onopen = () => ask(1, 'hello', { protocol: 4, user: 'Ana', password: 'Thesis-2027' }) // yours
socket.onmessage = async ({ data }) => {
  const frame = JSON.parse(data)
  if (frame.id === 1) ask(2, 'export_office', { format: 'docx' })
  if (frame.id !== 2) return
  console.log(frame.result)
  const file = await fetch('/api/exports', { method: 'POST', body: JSON.stringify({ export: frame.result.export }) })
  const link = document.createElement('a')
  link.href = URL.createObjectURL(await file.blob()); link.download = 'Report.docx'; link.click()
}
```

3. Open `Report.docx`. After `socket.close()` the same `fetch` answers 404.

## The scenarios

| Scenario | Test | Left for the dialog |
| --- | --- | --- |
| Ana exports a text to Word | `export_files.rs`, `must_not_break_ana_exports_what_she_typed_just_now`; `libreoffice.rs`, `must_not_break_libreoffice_reads_what_was_written` | saved as "Report.docx"; says that everything is in it; Word itself |
| The words Ana typed just now | the same; `lock_sessions/exports.rs`, `must_not_break_each_window_exports_what_it_draws_while_one_types` | sends its unsent typing first |
| Cem is typing in the same text | `syncing`, `what_someone_is_typing_on_another_device_is_exported_as_the_window_shows_it`; `offline/exports.rs`, `must_not_break_words_whose_lock_session_just_ended_are_exported_once` | |
| Ana and Cem have each written while they were apart | `offline/exports.rs`, `each_exports_their_own_words_after_both_wrote_apart` | |
| Words that are easily damaged; an empty text | `libreoffice.rs`; `export_files.rs`, `words_that_are_easily_damaged_arrive_as_she_wrote_them` | Word itself |
| What Ana deleted; the file doesn't say who wrote the text | `export_files.rs`, `must_not_break_only_the_text_leaves` | says before that history, chat and who wrote what stay |
| The document stays as it is | `lock_sessions/exports.rs`, `an_export_ends_no_lock_session_and_makes_no_step` | |
| Ana saves the file all the same; cancels; picks another format | `window/exporting/tests.rs`, `must_not_break_what_a_file_cant_hold_is_told_before_there_is_a_file_to_save`, `a_file_is_forgotten_once_she_cancels_or_asks_for_another` | the list, its words and buttons |
| Ben sends the file back unchanged | `export_files.rs`, `a_file_sent_back_unchanged_becomes_the_same_text` | |
| Ben corrects a word in LibreOffice | `libreoffice.rs`, `a_word_corrected_in_libreoffice_comes_back` | |
| Carla may only look | `syncing/invited.rs`, `ben_may_only_look` | the menu entry is there for her |
| Ana's device is locked | `export_files.rs`, `nobody_exports_a_locked_document` | |
| A name that a file can't have | — | all |
| The file can't be made | `window/exporting/tests.rs`, `an_export_that_goes_wrong_or_takes_too_long_is_refused_and_can_be_tried_again` | the words |
| A very long text | the same file, `must_not_break_she_types_on_while_a_file_is_made_and_one_given_up_stops`; `libreoffice.rs`, `libreoffice_reads_a_very_long_text` | |

## LibreOffice

`cargo test -p claudia-composes-office --test libreoffice -- --ignored` exports files, has LibreOffice open them and save them as flat
OpenDocument, and compares the paragraphs, with tabs, ends of lines and every space. It doesn't use claudia's own reader. The tests are marked
ignored, so the gate lists them as skipped where nobody asked for them; asked for, they fail without LibreOffice. In CI the job
"LibreOffice" runs them on every push. Tried once with a writer that didn't protect spaces at the end of a line: the check failed.

Ben's correction is made in the flat file that LibreOffice wrote, and LibreOffice saves the Word file from it. Nobody clicks in its window.

## What must hold for six formats

A new format is an entry in `OFFICE_FILE_FORMATS` and its code in `FileFormat`, here and in the protocol. The window's route, the limits and
the wire stay as they are, which the made-up slides show both ways (`must_not_break_a_format_of_another_app_needs_one_entry_only` and
the test of the losses).

- **odt** is that entry alone: its pieces are the text's.
- **A workbook or slides** bring what the document host hands over, a variant of `DocumentToExport`, and an `AppPiece` that cuts it into
  pieces, each made as the writer asks for it. The window's task asks its document host for a text today; it will ask for the document
  of its app.
- **A new loss** is a variant of `LossKind`, once in `claudia-office` and once in the protocol; the compiler asks for the rest.
- Points 1 and 2 of the build plan's eight are the package's, 3 to 5 the mapping's. Points 6 to 8 are held by the layering check:
  the document host hands over exchange values and knows no file format.

## Threat note

The way out is as dangerous as the way in: a file leaves the protection of the document for good, on purpose.

- **Somebody who only knows a document's id** gets nothing. A file is made only for a window that signed in to the document, and given out
  only for a token of 128 random bits that this window was told.
- **Another site** can neither ask nor fetch: the check of D3101 holds for the socket and the route, and the answer allows no other
  origin to read it.
- **Programs of the same person** on the same computer can do what a window can, if they know the password (D3101).
- **A locked document** has no windows, and so no exports. When the program stops, every file and token is gone.
- **What leaves is the text and nothing else.** The writer gets paragraphs of plain words: no ids, authors or times reach it. A test unpacks
  a file and searches names of parts, contents, comments and extra fields for deleted words, the user, who is invited, the device, every id
  and time the program tells of the document. Each part's time is 1 January 1980.
- **What others type** can be in the file though they never finish it (D3258).
- **Nothing is written to the disk** by claudia, and no browser keeps the answer. The saved file is the person's own, readable by
  anybody who gets it.
- **Logs** have no words, name, loss or token (`must_not_break_nothing_of_an_export_is_logged`). As for the import, Rust's own message of a
  panic is a gap (`doc/open-points.md`).
- **No export is recorded** until the exit record is built, which the owner accepted on 2026-12-28.

## Measured

A release build on the owner's computer, with a load of 60 from other sessions; the best of twelve runs. 245 kB of text are about 100 pages;
4.1 MB is the largest text that can be imported.

| | 245 kB | 4.1 MB |
| --- | --- | --- |
| The document host gives the text | 7 ms | 0.14 s |
| The file is written, on its own thread | 10 ms | 0.14 s |

Nobody's key is taken in while the document host gives the text, so an export costs others at most that long, once. In the largest text a
single key takes 0.26 s anyway (`e18-10-device.md`).

## Changed in other slices

- The import: its list of formats and what it holds moved to `office_files/` and `held_by_token.rs`, with the same behaviour and tests.
- The protocol: `ImportLoss`, `ImportLossKind`, `ImportLossEffect` and `ImportedFormat` lost their "Import". On the wire nothing changed.
- Previews between devices (`peer_places.rs`, E18.9): a preview is shown no more once the result of its lock session is here. The result and
  the release come one after the other, so a window drew the words twice for a moment, and an export then kept them twice.
- `web`: only those names, in three files and two tests.

## Beside E18.9

- **`ComposeView`** (D3269) is not the text that is exported. It is what the document holds, with ids, for the devices of people who may only
  look. An export is what one window draws, with its author's pending words and others' typing, and without ids (`text_to_export`).
- **Cut-offs** (D3268), once the server uses them, neither hide a preview wrongly nor show words twice, as the code stands. A claim that ends
  with a cut-off no longer holds, so its preview is forgotten in the finishing step, before previews are read. A refused result
  hides its preview as any result does: the lock session is over, and its words don't count. Read, not tested: no cut-off reaches the
  server yet. Whoever connects them has to end with `finish` after judging again, as `follow_the_people` and signing in do.

## Assumptions

- A preview is laid over the text as `window-marks.ts` and `editor-marks.ts` do it. The rule is there twice, once in each language.
- Characters nobody can see and no office file can hold are left out without a word, as in every exchange value (D3248).
- While two devices catch up, a preview can be here before its claim. Whether its result is here too can't be told then, so for that moment
  words can still be shown, and exported, twice. No test has met it.
- A window that asks for another export wants the one before no more.

## Not done

- Two windows were tried by hand in the running program: typed in one, exported from the other, on 2026-12-28, in Chromium only.
- The dialog, its words, and the file's name (slice H).
- Nobody has opened an exported file in Word (`doc/open-points.md`).

## Mutants

`cargo mutants --in-diff`, two at a time under a memory cap of 6 GB: 121 mutants. None survives but one that can't be told apart
(`.cargo/mutants.toml`): a claim and a step of one opening never have the same stamp. Seven builds were killed at the cap; they were tried
again one at a time. The 13 that ran into the time limit leave a window waiting for an answer that never comes.

## Dependencies

None new for the program: `claudia-exchange` is ours. The tests use `zip`, in the build already by `claudia-office-package`; MIT. The alternative
was to unpack the file with the code that wrote it.
