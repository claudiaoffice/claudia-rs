# E18.10 · A Word file becomes a document on this device

Slice E of `doc/notes/e18-10-build-plan.md` (Taiga #1233, #1237), over the mapping (`e18-10-mapping.md`) and the exchange values
(`e18-10-exchange.md`). The decisions are D3254, with every limit and its reason, and D3255, both agreed by the owner on 2026-12-27.

| Where | What |
| --- | --- |
| `claudia-protocol`, `imports.rs` | `FileToImport`, `ImportRefused`, `ImportEnded`; `Hello::import`; `ErrorCode::ImportGone` |
| `claudia-server`, `web/imports.rs` | The route: takes a file in, answers, and keeps the answer open |
| … `imports.rs`, `imports/` | `ImportLimits`; `formats` (the one list of formats), `reading` (one file, on a thread of its own), `held` (until Import) |
| … `documents/creating.rs` | `DocumentToCreate::start`, `new_text`: every document is created with ready primitives |

## For slice F

`POST /api/imports`, the file as the body, its name in `x-claudia-name` through `encodeURIComponent`. Status 200 begins with one line,
and the answer then stays open:

```json
{"import":"5b1f…","name":"Report.docx","format":"docx","app":"composes","size":4238,"suggested_name":"Report",
 "losses":[{"kind":"footnote","effect":"changed","count":2,"details":[]}]}
```

- **Import:** the usual `hello` with `create: true`, `name`, `user`, `password`, and `import` with that token. On `weak_password` ask for another
  password and send the same token again.
- **Cancel, in every phase:** abort the request. Nothing else is needed when the window closes.
- **Read the first line while the request goes on:** with `XMLHttpRequest`, which can tell how much was sent, from `responseText` at
  `readyState` 3, not in `onload`. Keep the request until the new document's window is welcomed: aborted earlier, the token is gone.
  Keep a reference to it too, as a browser may end a request that nothing refers to.
- **The last line** is `{"ended":"used"}`, `expired`, `replaced` or `stopping`. After `expired` and `replaced`, and on `import_gone`, send the `File`
  again without asking the person. No last line means that claudia is gone.
- **The losses** come in the order of the mock: what is gone first. The types are in `protocol-4.generated.ts`; a `Record<ImportLossKind, …>`
  makes the compiler ask for each kind's words. `text-look` and `page-layout` have a count that says nothing.
- **A second file in one dialog:** abort the first.

A refusal is a whole answer:

| Status | Answer | Words (mock 1) |
| --- | --- | --- |
| 422 | `{"error":"password_protected"}` | D |
| 422 | `{"error":"damaged"}` | E |
| 422 | `{"error":"too_large"}` | F: more text than claudia can import at once |
| 413 | `{"error":"file_too_large","most_bytes":134217728}` | New: the file itself is too large |
| 422 | `{"error":"not_this_format","named_as":"docx","looks_like":"picture"}` | G; `looks_like` may be missing |
| 422 | `{"error":"unknown_kind"}`, with `looks_like` perhaps | New: a kind that claudia doesn't import |
| 422 | `{"error":"took_too_long"}` | New: try again, or a smaller file |
| 400 | `{"error":"bad_request"}` | A mistake of the page: no name, or one that cannot be read |

`web/app/lib/open.ts` still sends to the predecessor's `/api/uploads`, whose `upload` is `import` here and `suggested_id` is `suggested_name`.
`hosted`, `kind`, `keep`, tags and description are gone: a kind that isn't imported is refused, and the file isn't kept (D3240).

## Trying it without the dialog

1. `cargo run -- --data /tmp/claudia-try`, and open the address it logs in a browser.
2. In the browser's console on that page:

```js
const pick = document.createElement('input'); pick.type = 'file'
pick.onchange = async () => {
  const file = pick.files[0]
  const answer = await fetch('/api/imports', { method: 'POST', headers: { 'x-claudia-name': encodeURIComponent(file.name) }, body: file })
  window.reader = answer.body.getReader() // kept, as a browser may end an answer that nobody holds
  const { value } = await reader.read()
  window.told = JSON.parse(new TextDecoder().decode(value)); console.log(told)
}
document.body.append(pick)
```

3. Choose a file with the new button at the end of the page, such as `tests/office/docx/report.docx`. The console shows what was told. The working
   folder, `/tmp/claudia-try/Claudia`, is empty.
4. Import it:

```js
const socket = new WebSocket(`ws://${location.host}/api/docs/new/ws`)
socket.onmessage = (message) => console.log(message.data)
socket.onopen = () => socket.send(JSON.stringify({ id: 1, method: 'hello', params:
  { protocol: 4, user: 'Ana', password: 'Thesis-2027', create: true, name: told.suggested_name, import: told.import } }))
```

5. Load the page again: the document is on the front page, and opens with that name and password. Reloading before step 4 is Cancel.

## The scenarios

| Scenario | Test | Left for the window |
| --- | --- | --- |
| A report with two footnotes | `import_files.rs`, `must_not_break_a_report_with_two_footnotes_is_told_of_and_then_made`; `word-import.spec.ts` | its words, the button |
| Ana cancels | `what_is_given_up_leaves_no_document`; `word-import.spec.ts` | aborts the request |
| Nothing is lost | the mapping's `nothing_is_lost` | no further question |
| The Word file stays as it is | `word-import.spec.ts` | |
| There is a "Report" already | `a_second_report_gets_a_file_of_its_own`; `word-import.spec.ts` | |
| What is gone comes before what is changed | `a_file_is_told_with_what_will_not_come_along` | two headings |
| Many of one kind; bold words; something unknown; words that survive; tracked changes; comments | the mapping's, in `scenarios.rs` | the words |
| A file that can't be imported | `each_reason_is_told_apart`, `a_file_that_cant_be_imported_says_why_and_makes_nothing` | the words, choosing another file |
| The open documents don't notice | `word-import.spec.ts`, with two devices | |
| A small file that unpacks to something enormous | the same test; `what_is_held_of_a_part_is_held_to_its_limit`, `what_is_kept_of_all_parts_is_together_held_to_its_limit` | |
| A file with macros; one that points to the internet | the mapping's | |

What an import leaves (D3247) is read back from the document's own file by `RecordedImport::of` in `import_files.rs`; a second
device has the same creating step (`word-import.spec.ts`).

## What must hold for six formats

`must_not_break_a_format_of_another_app_needs_one_entry_only` (`web/imports/tests.rs`) adds a made-up format of slides: an entry in the list, and
what its pieces start a document with. The route, the hello, the documents and the document host are untouched, and the document
starts with its slides and its import record. For xlsx: `ImportFormat::of::<ExcelFormat>()`, `ImportedPiece` for the workbook's pieces, and in
`FileFormat` and `ImportedFormat` its code. Two things wait for that story: a workbook over 4 MiB needs several steps (D3240), and
the welcome says `composes` for every document.

## Threat note

The file is untrusted, and so is whoever sends it.

- **Another site** cannot send one: the check of D3101 holds for the route, and the header with the name makes a browser ask first,
  which nothing answers. It cannot guess a token either, of 128 random bits.
- **A file made to do harm.** Reading is held to limits of size, unpacked size, ratio, parts, depth, memory and time, on two threads at
  most. What it held at a time had no limit before this slice: 32 MiB of XML took 2.7 GB. Nothing in it is run or fetched.
- **A mistake in a reader** ends that import as `damaged`, and nothing else.
- **The file's name** is never a path: only its last part is kept, without control characters, and the document's file is named by the
  working folder's own rules (D3221) from the name in the hello.
- **Logs** have neither names, words, details nor tokens (`must_not_break_nothing_of_a_file_is_logged`). One gap: Rust's own message of a panic,
  which may quote the file (`doc/open-points.md`).
- **Programs of the same person** on the same computer can call the route, as every other (D3101).

## Measured

A release build on the owner's computer (22 cores), with a load of 17 from other programs. 245 kB of text are about 100 pages; 4.1 MB is
the largest text there can be.

| | 245 kB | 4.1 MB |
| --- | --- | --- |
| Read and told | 0.08 s | 0.05 s |
| Made, with the password | 0.5 s | 0.8 s |
| Its paragraphs, for the window | 0.02 s | 0.3 s |
| Opened after a restart, with the password | 0.5 s | 0.7 s |
| **A key typed in it is answered after** | 0.05 s | **0.26 s** |
| A key typed in another document: nothing read, then two such files read all the time | 43 ms, 41 ms | 42 ms, 41 ms |

So the largest text opens within a second or so, and typing in it lags. With a load of 60 a key took 2.9 s. That is the cost of each edit, which
grows with the text, and not the import's (`doc/open-points.md`). How long the window takes to draw 8,000 paragraphs is not measured.

## Changed in other slices

- Package: `ReadLimits::held` and `HELD_NAME`, `Limit::Held`, `XmlReader::keeping_items`. Word library: `PartToRead::read_to_keep`, which the mapping reads
  notes with.
- `claudia-office`: `ImportRecord::file_name`; `ReadLimits` and `StopSignal` come from there, as the server may not use the package layer.
- `creating::text()` in the document host is gone; everybody uses `body_key()`.

## Assumptions

- A file that is not imported is of an unknown kind, unless its name claims one that is. Pictures are told apart, as mock 1 has them,
  and no other kinds.
- A suggested name loses an ending of three or four letters or digits, and no other.
- Cancel after Import was pressed is too late: the document is made.
- A mistyped name or password keeps the file. So does a document that could not be saved.

## Not done

- The dialog, and the predecessor's upload in `web` (slice F).
- The history says "Created the document" for an import. That it was one is Taiga #1238.
- Nobody has tried the open answer behind Nuxt's development server, which passes requests on.

## Mutants

`cargo mutants --in-diff`, under a memory cap: 141 mutants, none survives. Two did at first, in `ImportRecord::file_name`. Those that run into
the time limit leave a reader or a page going without end, which is how the tests notice them.

## Dependencies

`futures-util` and `percent-encoding`, both in the build already by `axum`; MIT or Apache-2.0. The first makes the answer that stays open. The
second reads the file's name; the alternative was to write that by hand.
