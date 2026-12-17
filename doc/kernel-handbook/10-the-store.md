# 10 · The store

## The problem

Ana types "b". Her laptop makes step `A2`, sends it to Ben, and then the battery dies before `A2` reached her disk.
Ben's replica has the "b", and he types "!" after it. When Ana's laptop starts again, in a new opening (chapter 1), her
replica knows only `A1`. Her own "b" is gone from it, and Ben's "!" waits in her causal buffer for a step that only
the others can hand back. Had her laptop told no one before the disk kept the step, the "b" would simply not have
happened, on every replica alike.

A claim sent before it was stored is worse: after a crash the laptop would not know of a lock that everyone else
respects, and recovery (chapter 9) cannot release a claim the replica does not know of. Once the claim is older than
the longest session time it no longer refuses anyone (chapter 8), but every step that touches the part stays hidden,
on every replica, until someone releases the claim, and nothing does.

## What the kernel does

### A replica owns its store, and stores before it tells

The kernel does no I/O. It talks to storage through the trait `Store` (D3035, D3050), which keeps:

| What                       | How                                                                       |
| -------------------------- | ------------------------------------------------------------------------- |
| Sealed steps               | Appended, keyed by their id; read by id, or as every step not in a version vector, in the order appended |
| Blobs (pictures and such)  | Put and got by an address the caller gives (D3054)                        |
| The lock stream            | `append_lock`, `locks`, `prune_locks`, and the floor (`lock_floor`) (D3067) |
| One saved lock session     | `save_session`, `session`, `clear_session` (D3067)                        |

`Replica<S: Store>` owns its store. `Replica::new(opening)` keeps everything in memory (`MemoryStore`);
`Replica::open(opening, store, rights)` reads a stored document back, in a new opening with a new id (D3074).

The rule is **durable before told** (D3035, D3050):

- `make` seals the step and appends it to the store, and only then delivers it, applies it and hands it back to be
  sent.
- `receive` appends each step it is about to deliver, so the store holds the steps in delivery order.
- A lock entry is stored before it is delivered or sent (D3060).

![Figure 1](figures/durable-before-told.svg)

**Figure 1.** `make` on Ana's laptop: the step is stored (2) before it is delivered and applied (3), and before anyone
is told (4).

And the other half: **a store failure means the step did not happen**. Worked through
(`a_step_whose_store_failed_did_not_happen` in `tests/storage.rs`):

1. Ana types "a": step `A1`, stored, delivered.
2. The disk fails. Ana types "b". `make` returns `MakeError::Store`; nothing was delivered, and `A2` is not in her
   version vector. Nothing was sent.
3. The disk works again. Ana types "c". It takes the counter `A2`, which nobody ever saw.
4. Opening the store gives the same content as the replica had.

On receipt (`a_received_step_whose_store_failed_waits_and_those_before_it_stay`): Ben's laptop holds Ana's "b" and "c"
in the causal buffer. "a" arrives; storing "a" works, storing "b" fails. "a" is delivered; "b" and "c" wait, and the
error names what was delivered (`ReceiveError`). The next `receive`, even of a step already here, retries them.

### Opening replays

`Replica::open` reads every stored step once, in the order appended, unseals it, replays it through the history with the
same rights check as when it first came (D3042), and applies the allowed ones. Errors name the step that cannot be
unsealed or replayed (`OpenError`). The new opening counts from 1 under its own id, so it never makes a dot an earlier
opening made, whatever the store holds (`a_new_opening_counts_from_one_after_the_stored_steps`). Beside the store the
program keeps the author id and the list of its openings that did not close cleanly (chapter 9); neither is the kernel's
(D3074).

### Sealed bytes with a format byte

A step is sealed (encrypted and signed) on its author's device when it is made, and stores and other devices only ever
hold those bytes (D3025). Until M9 sealing is the identity: the sealed bytes are one byte naming the step format
(`STEP_FORMAT`, now 1), then the step encoded with `postcard` (D3051, D3052). Unsealing refuses a newer format
cleanly, and refuses bytes that are not one whole step of this format or hold a step with another id than the one they
are kept under. Stored bytes are never encoded again.

A test pins the bytes of format 1 (`the_bytes_of_format_1_do_not_change` in `tests/sealing.rs`). `postcard` is not
self-describing, so any change to a field of a step changes the format and must take a new format number.

### The plain-file store

For development there is a store that writes files, `PlainFileStore`, in the crate `claudia-document-file` above the
kernel (D3053). It writes nothing encrypted; M9's document file comes beside it, behind the same trait. A document is a
folder:

```
my-document/
  steps/00000000000000000001      one file per step, numbered in the order appended
  steps/00000000000000000002
  blobs/<hex address>             one file per blob
  locks/<number>                  one file per lock entry, with the gaps pruning leaves
  lock-floor                      the floor of pruned entries
  session                         the one saved lock session
```

Every file starts with four bytes naming its kind, two bytes of format version (`FILE_FORMAT`, now 1) and eight bytes
of length. Every file is written to a temporary file beside it, flushed, renamed into place, and the folder flushed, so
a crash leaves the old state or the new one, whole. Opening reads every step file once: a file cut short is reported as
torn, a newer format is refused and left as it is, and temporary files a crash left are deleted. Only the ids stay in
memory. One writer per document.

A prune writes the floor first and deletes a claim before its releases (D3067), so a prune cut short leaves entries the
floor already counts, which opening takes in as before the prune.

### Blobs

A blob is kept under a 32-byte address: the SHA-256 hash of its sealed bytes, computed by the caller (D3054). The store
does not hash and cannot tell a wrong address. A blob put at an address already taken leaves the first one, since the
address names its content.

## Why this way

**Tell first, store after.** The problem above: a replica that lacks its own step until others hand it back, and a
claim that nobody releases (D3035, D3050). With an id kept per device and document, it was worse: the restarted
replica made a second `A2` with another content, which no replica can repair. A new id at every opening rules that
out on its own (D3074).

**A store passed to each call.** One could then make a step without storing it, or store it in another store. A
replica that owns its store has one path (D3050).

**An in-memory `make` beside a stored one.** An unstored path in the public interface invites the problem above. The
memory store is a store like any other (D3050).

**One file, appended to.** A torn tail needs a checksum and a repair. One file rewritten per append grows in cost
with the history. A file per step, renamed into place, costs the same for every append (D3053).

**JSON or `bincode` for the bytes.** JSON is larger and not one encoding per value, which matters for bytes that are
hashed and signed in M9; `bincode` was not allowed by the owner. `postcard` is compact and deterministic (D3052).

**A hash function in the kernel.** All cryptography, hashing included, lives in `claudia-crypto` behind traits; no
other crate depends on a primitive's crate. So the caller gives the blob's address (D3054).

**Redaction and snapshots now.** D3035 names `redact` and snapshots carrying undo units. With sealing as the identity
there is no content key to throw away, and the sealed format has no split between envelope and content, so `redact`
waits for M9 (D3035, D3050). No snapshots exist yet, so the undo units they will carry are not built (chapter 7).

## Decisions and tests

- D3025: a step is sealed and signed when it is made.
- D3035: the storage interface.
- D3050: a replica owns its store and stores a step before it delivers it; a store failure means the step did not
  happen.
- D3051: serde for encoding steps.
- D3052: postcard encodes a sealed step, after one byte of format version.
- D3053: the plain-file store in `claudia-document-file`.
- D3054: a blob's address is given by the caller.
- D3067: the store keeps the lock stream and one saved session.
- D3074: a replica is opened with a new id every time; the author id and the openings not closed cleanly are kept
  beside the store.
- Tests: `tests/storage.rs`, `tests/sealing.rs`, `tests/cost.rs` (making and receiving a step ask the store the same
  however long the history; opening reads it once), `crates/claudia-document-file/tests/plain_file_store.rs`.
