# E18.2 · Document ids typed through `Documents`

Task #1127 of the first P2P cut, after #1046 (`e18-2-create-open.md`) gave the program one type for a document's id,
`DocumentId` (D3110). The owner agreed the scope on 2026-12-19 (the code-architecture talk, candidate 2, Q1–Q5): a
document id is parsed in exactly three places, where it comes in as text, and is a `DocumentId` everywhere further in.
It is a pure refactor: nothing changes in behaviour. No new decision; it follows D3110.

| Item | Where | What changed |
| --- | --- | --- |
| `Documents` | `documents` | Its map is keyed by `DocumentId`; `attach_window`, `connection`, `connect`, `debug_fingerprint` and `program_run_id` take a `DocumentId`, and none takes a string |
| `DataFolder::open_document`, `has_document` | `program` | Take a `DocumentId` |
| `DataFolder::document_ids` | `program` | Returns `Vec<DocumentId>`: an edge, where folder names are parsed |
| `DataFolder::check_document_id` | `program` | Gone |
| `Windows::hello` | `window` | An edge: parses the URL's id when the hello opens a document, not when it creates one |
| `fingerprint` | `web::debug_route` | An edge: parses the path's id |
| `hello`, `Exchange` | `connection::exchange` | Hand the hello's `Dot` to `Documents` as a `DocumentId`, with no text in between |
| `Connections::start` | `connection::dialling` | Takes the dots from `document_ids()` with no parse |

## How it works

- **The three edges.** The window's route `/api/docs/{id}/ws` parses the id in `Windows::hello`, once the hello has
  come: a string that is no id is refused as before, `bad_request`, then close 4400 (D3104), through
  `handshake::not_opened`. A hello that creates a document ignores the URL's id, as before. The debug route answers
  404 for a path that is no id, as it did when `debug_fingerprint` found nothing for it. `DataFolder::document_ids`
  passes over a folder whose name is no id, and logs it when the folder holds a document's file, as before.
- **D3114, as the owner changed it on 2026-12-19** (pull request 62): capitals in a document's URL are refused, with
  no lowercasing. Nothing lowercased an id before this task, so no code changed for it; tests now ask at each edge.
- **The peer protocol** carries the creating step's `Dot` in binary in the hello (D3161, D3165). That wire form
  differs from D3110's text form and stays as it is. There was no conversion function in `connection/document_id.rs`
  (the task's description named one); the conversions were inline in `exchange.rs` and `dialling.rs`, a `to_string()`
  and a `parse()`, and are gone.
- **`Error::NotADocumentId`** now comes only from `DocumentId::from_str`, so only from an edge.

## Tests

- `tests/window_handshake.rs`: a hello to `Not-An-Id` and to `00000000000000AA-1` is refused with `bad_request` and
  4400; the lowercase id of no document here gets 4404, so a lowercased URL would show.
- `tests/debug_route.rs`: the fingerprint of an open document in capitals is not found; `..%2Fetc` is not found.
- `tests/data_folder.rs`: folders named in capitals, with leading zeros, a counter of 0, a short opening, or no id at
  all are passed over by `document_ids`, a document's file in each; the one well-named folder is listed.
- `tests/document_host.rs`: the tests that asked `Documents` for `"../elsewhere"`, `"notes"` and `"not one"` moved to
  the edges above; `open_all` now checks `document_ids()` lists exactly the two documents.
- Every other test passes `DocumentId` constants, built with the `const fn`s `DocumentId::of_creating_step` and
  `OpeningId::from_random`. The window clients' `LETTER` stays a string: it only builds URLs, which are the edge.

## Assumptions

- `document_ids()` is now sorted by `DocumentId`'s order (the opening, then the counter as a number) instead of by
  the folder name's text. The two differ only for one opening with counters of two hex digits or more, which no
  document has: a creating step is its opening's first dot.
