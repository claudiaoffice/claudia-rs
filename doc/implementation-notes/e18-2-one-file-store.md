# E18.2 · A document is one file

Task #1098, of the first P2P cut. A document's store is one file of JSON Lines, unencrypted, readable with `jq`,
behind the same `Store` trait, so the kernel and the document host are untouched. It replaces the plain-file store's
folder (D3053), which could not be mailed or copied as one file. Decisions: D3087 (the file; agreed with the owner on
2026-12-18), D3088 (the saved session stays beside the file; agreed with the owner on 2026-12-17), D3086
amended in place (the program's document folder holds the file).

| Item | Where | What it is |
| --- | --- | --- |
| `JsonLinesStore` | `claudia-document-file`, `json_lines` | The store: `open(file, session)`, and the `Store` trait |
| `Error` | `error` | `Io`, `NewerFormat`, `Damaged` (a line, by number), `Failed` (after a failed flush), `Corrupt` |
| `FILE_FORMAT` | `record` | 2: the format of the document's file and the session file |
| lines | `record` | A record per line, its type `t` first, its CRC-32C last; the first line names the format |
| index | `index` | Ids, offsets and lengths of the live lines; the scan at opening, torn tail and damage |
| compaction | `compact` | At opening, past 1 MiB and a quarter of the file dead |
| saved session | `session` | `session` beside the file, written atomically |
| `crc32c`, `base64` | `crc`, `base64` | Written in the crate, against the published check values |
| `DocumentFolder::file`, `::session` | `claudia-server` | `document.jsonl` and `session` in the document's folder, in place of `store()` |

`PlainFileStore`, its frame and its tests are removed; its tests live on as the contract every store passes
(`behaves_as_a_store`, run against `MemoryStore` and `JsonLinesStore`), and the kernel's convergence harness runs
against replicas kept in files.

## How it works

- **The file.** `{"claudia":2,"kind":"document-store"}`, then a line per step, lock entry, prune (its ids and the
  floor) or blob. Ids are `{"o":"<16 hex>","n":<counter>}`; sealed bytes and blobs are base64 with padding. Each
  line ends in `,"crc":"<8 hex>"}`: the CRC-32C of the bytes before `,"crc"`, so the line read is checked without
  writing it again. Unknown types, fields and values are refused.
- **Appending.** One write of the line at the length the store vouches for (`write_all_at`; Windows: `seek_write`, as a
  handle that only appends can neither cut nor flush there), then `sync_data`, before the store returns. Before each
  write the store compares the file's length with the length it vouches for: longer means a torn tail or what a failed
  write left, cut off with `set_len`; shorter means someone else cut the file, refused. A failed flush sets `failed`
  and cuts its line off if it can (`set_len`, best effort): every later write is refused, and the file is opened again
  only after the program restarts, as the line may be in the system's cache alone, and a store opened in the same
  process would read it and write after it, leaving a hole if a power cut then lost it. A step appended twice is
  `Error::Refused`: the caller broke the contract, the file is fine.
- **Opening.** Makes the file's folder and the file with its first line (atomically) if missing, and takes the file's
  canonical path into the program's set of open files (`guard.rs`), until the store is dropped: a second store on it,
  under any spelling, is refused with `Error::AlreadyOpen`. Other programs are kept out by the data folder's lock
  (D3084). A lock on the file (`File::try_lock`) was tried first: on Windows it kept every other reader out, so the
  file could not be copied while open, and the owner chose the guard (2026-12-18). Reads the
  first line: a newer format is refused before anything is changed. Reads every line once; a line that is not a whole
  record with its CRC right is torn if it is the last, damage if any line follows it, as a crash tears one line at
  the most. Then deletes `document.jsonl.tmp` and
  `session.tmp` that a crash left, and compacts if worth it, opening the compacted file anew.
- **Reading.** A step, lock entry, floor or blob is read at its offset (`read_exact_at`, which leaves the appends
  alone; Windows: `seek_read`), and its CRC checked again.
- **Pruning.** One line, written whole or not at all, naming the entries pruned of those here and holding the floor.
  The lines of the entries it names, and the prune it replaces, are dead.
- **Compaction.** The first line and the live lines, copied byte for byte in order to `document.jsonl.tmp`, flushed,
  renamed over the file, the folder flushed. A failure before the rename leaves the file as it was and is not an
  error; once renamed and the folder flushed, the file is opened anew. If the folder cannot be flushed, opening fails:
  a power cut could bring the old file back without the steps a store on the new one took.
- **The saved session.** `{"claudia":2,"kind":"saved-session","b":"<base64>"}` in the file `session`, written as
  `author.toml` is; `clear_session` deletes it. Never a line of the document's file, so the file that travels carries
  no unfinished typing (D3088).

## Dependencies

`serde` and `serde_json`, which the workspace has already (`claudia-protocol`, `xtask`). Base64 and CRC-32C are
written in the crate (about 150 lines with their tests), so no new dependency needs the owner's approval; a crate such
as `base64` or `crc32c` can take their place later without changing the format. `claudia-server` takes
`claudia-document-file` as a dev-dependency for its copied-file test; the document host (#1042) will make it a
dependency.

## Assumptions

- **Counters as JSON numbers.** A counter above 2⁵³ would lose precision in `jq` only; Rust reads it exactly, and no
  opening counts that far.
- **The last line's bit rot** looks like a torn tail and is dropped: an acknowledged record can be lost. D3074 makes
  that harmless (no id is used again, and the others hand the step back).
- **Lowercase hexadecimal** only, as written; anything else is refused.
- **Compaction at opening only**, as nothing in the file dies while typing with the session beside it.
- **The file's name** is `document.jsonl`, which says what it is; M9's encrypted file can take a name of its own.
- **One store** per file in a program, by canonical path: a hard link to the file is another path, which the guard
  does not see; nothing in claudia makes one.
- **A failed write** that wrote part of a line leaves it in the file until the next write cuts it off; a reader in
  between sees a torn tail, which it passes over.
- **A step appended whose flush failed** may be in the file after a crash, though `append` returned an error; the
  plain-file store had the same, and D3074 makes it harmless.

## Tests

- `tests/json_lines_store.rs`: the `Store` contract, against `MemoryStore` and `JsonLinesStore`; everything kept when
  opened again; the saved session beside the file, not in it; a replica opened from its file; the convergence harness
  with replicas in files.
- `tests/json_lines_store/crashes.rs`: the bytes of format 2, their CRCs worked out apart from the code; a torn last
  line (part of a line, zeros, no line feed) passed over and cut off at the next write; a damaged line refused and left
  as it is; two bad lines at the end refused as damage; a newer format refused with its temporary file kept; files not
  the store's; a step kept twice, and one appended twice; a file open already; temporary files a crash left; a failed
  write cut off; a file cut shorter while open, its last step then unreadable; a line changed while open, or replaced
  by a whole record of another type.
- `tests/json_lines_store/compaction.rs`: compacted past the threshold, not below it, with a lock entry under an id
  the last prune named appended after it, kept in its place; a crash during compaction; a compaction that cannot write
  its temporary file, and one whose rename cannot be flushed, which hands out no store (Unix, as a user the folder's
  permissions bind). The convergence harness opens a replica again from a copied file, as its store is still open.
- `tests/json_lines_store/session.rs`: the session file's text; newer, not the store's, out of reach.
- In the modules: CRC-32C and base64 against the published values; each record's line; lines cut short, changed, or
  with a type, field or value this version does not write; compaction's thresholds at the byte; a compaction that cannot write its temporary file or rename it, on every
  system, as CI's Windows gate cannot change a folder's permissions; after a failed flush,
  its line cut off and nothing more written (a failed flush itself cannot be caused without a file system that fails
  on purpose).
- `claudia-server`, `tests/copied_file.rs` (must not break): Ana's file copied into Ben's data folder opens as the same
  document under Ben's author id and a new opening id, without Ana's saved session; `tests/document_folder.rs`: the
  file and the session beside it.

## Mutants

`cargo mutants` on the changed lines: 248 mutants, none missed; one times out (`==` in the scan's end of file, which
loops for ever). Excluded with their reasons in `.cargo/mutants.toml`: `sync_parent` (as `sync_folder`, it shows only
when power is cut); Windows' loops that read and write at an offset, not built on Linux, where mutants run (CI's
Windows gate builds and tests them); `|` for `^` in base64, whose bits never overlap; `>=` for `>`
before the cut, which changes nothing. After the coordinator's review: 11 mutants on the lines it changed, none
missed; the 11 of compaction's thresholds, tested at the byte and no longer excluded, all caught.

## Second opinion

Fable, before the code, on the questions of the task: a minimal first line, typed lines, hex opening ids, a CRC per
line; lazy truncation to the length vouched for, and a poisoned store after a failed flush; compaction at opening only,
by a temporary file and a rename, a failure harmless; blobs inside; `PlainFileStore` removed, its tests kept as a
contract; the saved session beside the file. All followed. The owner chose the saved session beside the file on
2026-12-17.

## Left open

- A file restored from a backup alone, without its session file, can meet a session that names a claim and characters
  it lacks; Fable proposes setting such a session aside, which needs the kernel (Taiga #1102).
- A copied file carries its author's unreleased claim: on the replica it is copied to, steps in that stretch stay
  hidden (D3063) until the release arrives, which never happens if the two replicas never meet (Taiga #1100).
- `doc/notes/p2p-cut-architecture.md` still names `PlainFileStore` (Taiga #1103).
- CI's Windows gate builds and tests the Windows paths; mutants run on Linux alone, so the Windows loops stay
  excluded from them (Taiga #1104).
- A restored file that lacks a claim the others already have: nobody releases it once the opening has left the list
  (#1088's case, in every option).
