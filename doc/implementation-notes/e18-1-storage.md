# E18.1 · Storage behind a trait, unencrypted for development

Task #1015, on top of #1009, #1010 and #1011 (`e18-1-ids-and-steps.md`, `e18-1-text-sequence.md`,
`e18-1-registers.md`). It builds the storage interface of D3035: the trait the document file of M9 implements later,
a store in memory, and a plain-file store for development, with atomic writes from the start.

| Item                          | Where                    | What it is                                                                 |
| ----------------------------- | ------------------------ | -------------------------------------------------------------------------- |
| `Store`, `BlobAddress`        | `claudia_core::storage`  | Append sealed steps; read by id or as everything not in a version vector; blobs (D3050, D3054) |
| `SealedStep`, `STEP_FORMAT`   | `claudia_core::storage`  | A step's id and its sealed bytes: one format byte, then `postcard` (D3052)  |
| `MemoryStore`                 | `claudia_core::storage`  | Everything in memory; never fails                                          |
| `Replica<S>`, `OpenError`, `ReceiveError` | `claudia_core::replication` | A replica owns its store; stores before it delivers; opens by replay (D3050) |
| `PlainFileStore`, `Error`, `FILE_FORMAT` | `claudia-document-file` (new crate) | A folder per document, a file per step and per blob, written atomically (D3053) |

## How it works

- **Durable before told.** `Replica::make` builds the next step (`History::next_step`), seals it, appends it, and only
  then delivers and applies it. `Replica::receive` appends each step the history is about to deliver (a persist hook
  in `History::receive_persisted`) before delivering it. The store therefore holds every delivered step in delivery
  order, refused ones included, which `History::replay` accepts.
- **A store failure means the step did not happen.** A made step is not delivered; the device's next step takes its
  counter. A received step the store failed on stays in the causal buffer with those after it, and the next `receive`
  (even of a duplicate) retries them; steps delivered before the failure stay, and `ReceiveError::delivered` names
  them. A failed append leaves nothing a later read sees: the plain-file store writes the next number again.
- **Opening** (`Replica::open`) reads every step once, unseals it (refusing a newer format and bytes kept under
  another id), replays it with the same rights check, and applies the allowed steps: linear in the history. Errors
  name their step (`OpenError::Unseal`, `OpenError::Replay`). The device goes on after its own stored steps, which
  settles #1009's note that a device must not make its own counters again.
- **Sealing** is the identity until M9 (D3025): `[STEP_FORMAT] ++ postcard(step)`. One call site per path (`make`,
  `receive`), so M9 can inject a sealer from `claudia-crypto`.
- **The plain-file store** keeps `steps/<twenty-digit number>` and `blobs/<hex address>`. Each file: four bytes of kind
  (`cdst`, `cdbl`), format version (u16), body length (u64), body; a step's body is its device and counter, big-endian,
  then its sealed bytes. Writes go to `<name>.tmp`, flushed, renamed into place, the folder flushed (Unix). Opening
  makes the folders that are missing and flushes the document's folder and the one holding it, checks the numbers run
  from 1 without a gap, reads every step file whole, and only then deletes leftover temporary step files (one left
  among the blobs is never read), so that a store it refuses is left as it is. Only ids stay in memory. `put_blob` of
  a blob already there flushes the blobs' folder again: an earlier put may have renamed it into place and then failed
  to flush.

## Tests

- `claudia-core/tests/sealing.rs`: a step unseals to itself; the bytes of format 1 are pinned (a golden test, since
  postcard is not self-describing); a newer format, an older one, a cut, a longer or garbled step, and a step kept
  under another id are refused; the memory store by id, by version vector in order, and first blob wins.
- `claudia-core/tests/storage.rs`: a replica opened from its store equals the original and goes on after its own
  steps; refused steps are stored and refused again; an injected store failure (`Flaky`) on `make` leaves the replica
  unchanged and the counter free; one on `receive` part-way delivers the steps before it and keeps the rest waiting
  until the next receive; opening names the step it cannot unseal or replay, and fails when the store does. The
  property that every replica opened from its store has the same content, steps, heads and version vector (core.md:
  "Replaying the history gives the identical state") is now checked by the convergence harness (#1016).
- `claudia-document-file/tests/plain_file_store.rs`: one suite of what every store does, run against `MemoryStore` and
  `PlainFileStore`; steps and blobs kept across opening; a replica reopened from its folder; a step whose file cannot
  be renamed into place did not happen; a leftover temporary file is no part of the store and is deleted; files cut
  short at every part of the header and body, or longer than they say, are reported torn; a newer format is refused
  and the file left byte for byte, its temporary files too; a wrong kind, format 0, a body without an id, a gap and a strange file name are refused; unreadable folders,
  step files and blobs fail cleanly.

## Design questions

Asked of a second opinion (Fable); those that shape the interface are decisions.

| Question | Fable | Choice |
| --- | --- | --- |
| Where the plain-file store lives | `claudia-document-file`, as the plan names; call the type plainly | `PlainFileStore` there (D3053) |
| How a replica reaches its store | The replica owns it: no unstored path | `Replica<S = MemoryStore>`, `make` and `receive` return `Result` (D3050) |
| A received step whose store fails | Keep it buffered, one rule; carry the delivered ids | As Fable said (D3050) |
| Blobs: who hashes | The caller; no `sha2` in the kernel (crypto paper, decision 1) | Caller-given `BlobAddress` (D3054) |
| `redact` now | Leave to M9; needs the owner's agreement, since D3035 names it | Left to M9 (D3050's notes) |
| File layout | A file per step, temp + rename; refuse gaps; ids only in memory | As Fable said (D3053) |
| Format versions | Both: the step format and the file format are two interfaces | A byte per sealed step, a u16 per file (D3052, D3053) |
| After a failed append, poison the replica? | Poison, or refuse an existing id | Neither: a failed append leaves nothing a read sees, and the plain store writes the same number again; see below |

## Assumptions

- **Words.** "Store", "blob" and "sealed step" are the kernel's words from D3035 and D3025; the glossary has none of the
  first two. A "sealed" step in M1 is not sealed in the glossary's sense (readable only by users): sealing is the
  identity until M9.
- A failed append that in fact reached the disk (the folder flush fails after the rename) is overwritten by the next
  append, which takes the same number. If the process ends first, the step is in the store on the next opening though
  nobody was told of it: like a step made just before a crash. No poisoning is needed for that; Fable preferred
  poisoning for stores in general, which M9's document file may still choose.
- `append` is never given an id already stored: delivery never delivers a step twice. Neither store checks it.
- One writer per folder (coding standards §14); two processes would take the same numbers.
- On Windows the folder is not flushed after a rename (std cannot open a folder there); the rename's durability rests
  on the file system. The gate's Linux run tests the Unix path only.
- `receive` of a step that is here already now scans the buffer once more, to retry a step whose store failed.

## Left for later tasks

- Lock claims and the saved working copies of lock sessions (#1014), snapshots with undo units (#1012, and with them
  core.md's "a stale, foreign or missing snapshot changes only speed"): their content does not exist yet.
- `redact` (M9): a clear envelope for the fields kept, and a "delivered, not applied" replay of a redacted step. This
  departs from D3035 until then; the owner should confirm (no Taiga entry was made tonight).
- Sealing for real, the blob addresses' hash and checks of corrupt bytes beyond their length (M9: AEAD authenticates).
- Limits on sealed bytes from peers (M2, with the wire decoder).
- `MemoryStore` and the history both hold every step: memory doubles in tests; fine until measured.
- Two flushes per step make the plain store slow; it is not for benchmarks.

## Mutants

After the review below, on `lib.rs` and `durable.rs`: 41 mutants, 35 caught, 5 unviable, 1 missed, the same
`sync_folder` as before.

`cargo mutants` on the five changed source files of `claudia-core` (`history.rs`, `replica.rs`, `storage.rs`,
`storage/memory.rs`, `storage/sealed.rs`): 94 mutants, 56 caught, 38 unviable, none missed.

On the three files of `claudia-document-file`: 57 mutants, 44 caught, 6 unviable, 7 missed. Four were the two kinds'
magic (both `[0; 4]` or `[1; 4]`) and the header length used only for a vector's capacity: a golden test of both files'
bytes and a test with a blob file among the steps now catch the first, and the capacity went. One was `>` to `>=` in
the format check, after an arm that had already taken the equal case: the check is now one `cmp`. After that, 47
mutants, 41 caught, 5 unviable, 1 missed:

- `sync_folder` replaced by `Ok(())`: flushing the folder only matters when the machine stops between the rename and
  the disk's own flush. No test can tell without a crash harness that cuts power (coding standards §13 plans
  crash-injection tests); kept because durability before anyone is told needs it.

## Review

A review of the branch found, and fixed test-first where a test can see it:

- A new document's folders were made but not flushed: a power cut could lose `steps/` with a step `append` had
  reported durable. `durable::make_folders` flushes the document's folder and the folder holding it (no test can see
  a flush; see Mutants).
- A second `put_blob` of a blob returned at once, though the first may have failed after its rename, before the folder
  was flushed. It now flushes the folder.
- Opening deleted temporary files before it refused a newer format, changing a store it then left alone.
- A file longer than its header says was reported as "cut short"; it is now "not as long as it says".

Not changed: a stray file in `steps/` (such as `.DS_Store`) is still refused, as D3053 says; steps whose store failed
on `receive` wait in the causal buffer in memory only, as D3050 says, and a peer sends them again at the next sync;
`make` does not look in the causal buffer for its own steps, which only a store that lost durable steps could put
there; `PlainFileStore::open` and `Replica::open` each read every step once, so opening reads it twice but stays
linear. A throwaway fuzz test (200 000 cases of sealed steps changed byte by byte, then opened) found no panic.
