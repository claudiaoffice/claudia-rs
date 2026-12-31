# E18.1 · Opening ids: a new id at every opening, recovery across openings

Task #1087, after the owner's decision of 2026-12-17 in the talk on the first P2P cut's architecture (#1078). It
brings the kernel in line with D3074: the id in every dot names one opening of a replica, drawn anew every time it is
opened and never used again.

| Item | What it is |
| --- | --- |
| `OpeningId` | The id in every dot, `DeviceId` before: 128 random bits (64 until D3278) the host draws at every opening (D3074) |
| `Dot::opening`, `DotRange::opening`, `Stamp::opening`, `History::opening` | `device` before |
| `Replica::recover(openings, time, rights)` | Ends the saved session as a step of this opening, then releases every claim not released of the openings named; `recover_session` before |
| `Recovered { step, releases }` | What `recover` made, to be sent to the others |

## The rename

Only names change: the step format encodes the id as 8 bytes, as before, and no golden bytes changed
(`tests/sealing.rs`, `claudia-document-file`'s frames). Where "device" meant the id, or the counters and undo stacks
that follow it, the code and its comments now say "opening"; where it means the machine a replica is on (a saved
session kept on the device, a step sealed on its author's device, member devices acknowledging), it stays. The tests'
`ANA`, `BEN` and `CEM` are the openings of Ana's, Ben's and Cem's replicas. A test that opens a store again with the id
it was made under, which the host never does, still shows that the counters go on; the crash tests now open again
with a new id.

## Recovery across openings

The program keeps, beside each document's store, the list of its openings not closed cleanly, and the author id;
neither is the kernel's (Taiga #1041, #1045). Before any editing it calls `recover` with that list, and clears the list
when it returns `Ok`:

1. The saved session, if any, is ended as `end_session` ends it. Its result is made as a step of this opening, unless
   an opening that crashed while it recovered made it already: the saved session names the result's id before it is
   made, and `end_session` finds it by that id, whichever opening made it. Then the session's claim is released.
2. Every claim not released of each opening named is released, with its own author: a claim handed over before a
   crash, or made before a saved session that could not be saved. Only the openings named; this one when named.
3. The releases made are those of this opening's lock entries counted from the first `recover` would make, so the
   list is exact without a second record.

The old claim belongs to another claimant (author and opening), so until it is released it refuses the author's new
typing in this opening, and the recovered result is pending behind it: hidden on every replica until the release,
which follows at once, then counted after it. The claim made a step pending, so pruning keeps it for good (D3032): one
claim per crash, accepted by the owner. The result goes on this opening's undo stack, so the person can undo the
recovered typing; what they did before the crash cannot be undone any more, as accepted.

`Replica::release` checks no claimant, and neither does the lock stream when it takes in a release, so a release made
in one opening for another's claim was allowed already; nothing in `MakeError::NotHeld` (D3065) changed. D3074's notes
record why, and what signing must keep when it comes (M9).

## A claim others have and its own store has not (Taiga #1088)

`recover` can release only the claims its own replica knows. A claim that reached another device but not its own store
before a crash would stay unreleased, and the steps behind it would stay hidden on every replica for good: an expired
claim only stops refusing (D3063). D3050 rules this out, and `tests/claims_stored_first/` shows it on every path that
makes a lock entry. No kernel code changed.

- **Every own entry goes through `make_lock`**, which stores it before it delivers it: the claim a lock session begins
  with, every release (also one `recover` makes for another opening's claim), and plain `claim`. A store failure means
  the entry was not made; the opening's next entry takes its counter.
- **What the program can hand out to send** is the claim or release a call returns, `lock_entries()`, `claims()`,
  `Recovered::releases`, or the store itself. All of them come from delivered entries, and an entry is delivered only
  once it is stored: made here, received (`Locks::receive` stores before it delivers), or read back at `open`.
- **A session while apart** (`Branch::From`) claims nothing, so there is nothing a crash could leave held.
- **The hand-over at the longest time** that D3120 asks for is not in the kernel yet. Today a program can only claim the
  new words, then end the old session; the tests try that order. The call that comes later must make its entries
  through `make_lock` too, and these tests have to be extended to cover it.
- **A store that fails part way.** With the store failing at each write of every path, and then at every later write
  (as `JsonLinesStore` does after a failed flush), nothing unstored is ever handed out. After a crash, the next opening
  recovers, and the peer that was handed everything holds no claim unreleased. A property test does the same in any
  order, also with crashes while recovering.

Two things the kernel relies on, now written where they apply:

- **A store never keeps two entries with one id.** The replica gives a failed write's counter to its next one. So a store
  that cannot be sure a failed write is gone, such as a file whose flush failed, must refuse every write after it until
  it is opened again. The property test found this: a test store that took writes again after a failed write that
  landed kept two steps with one id, and opening failed. The `Store` trait's `append` and `append_lock` say so now.
- **An opening whose store failed is not closed cleanly.** A claim whose write failed may still be on the disk. The
  opening that wrote it doesn't know it, but the next opening reads it back and hands it out with `lock_entries()`. Only
  a `recover` that names that opening releases it. `recover`'s documentation says so, and a test shows such a claim
  stays held when its opening is not named.

For the program (#1045), which keeps the list of openings not closed cleanly:

- Put an opening on the list, durably, before its first write to the store.
- Take it off only at a clean close: no write to its store failed, and no claim of it is without a release in its own
  replica. Because every claim handed out is in its own store, that covers every claim any device has.
- Send only what the kernel hands out.

The suggested fix of #1088, keeping an opening on the list until every claim of it that any device reports has a
release, is therefore not needed: the rule above gives the same result from the device's own store.

Fable reviewed the paths: pruning, the causal buffer, `Replica: Clone`, recovering after a failed recovery, and
releasing another opening's claim. It agreed there is no gap in the kernel. It asked for the two lines above in the
trait and on `recover`, and advised against a compile-time guard (a stored-entry token) while `make_lock` is the only
place that delivers an own entry. That guard can come with the hand-over call.

## Tests

- `tests/claims_stored_first/`: every lock entry handed out was stored first, on each path, with the store failing at
  every write, cleanly or keeping the write; after a crash, the peer holds no claim unreleased (the must-not-break test
  of the key risk); the same as a property test. `tests/flaky/` gained the store that keeps a write it reports failed,
  then refuses every write.
- `tests/locks/sessions.rs`: a crash mid-session, then a new opening: the claim holds her new typing until recovered;
  the text comes back under the new id; Ben sees the result hidden until the release; the undo stack holds it; a
  second `recover` finds nothing. Recovering leaves one claim kept for good (D3032). Only the openings named are
  released.
- `tests/recovery.rs`, split from `tests/storage.rs` with the failing store (`tests/flaky/`): two crashes in a row,
  the second while it recovered (the result made, nothing released): the third opening names both, finds the second's
  result instead of making another, and releases the session's claim and one handed over. The tests of a failing store
  open again with a new id.
- `tests/storage.rs`: a new opening counts from 1, and undo reaches back to its start only.

## Second opinion

Fable chose the shape (one call, the openings named exactly, the releases returned, renamed `recover`), agreed that a
release from another opening needs no check now, and pointed out that the result is pending behind its author's old
claim; recorded in D3074.
