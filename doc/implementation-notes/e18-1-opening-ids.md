# E18.1 · Opening ids: a new id at every opening, recovery across openings

Task #1087, after the owner's decision of 2026-12-17 in the talk on the first P2P cut's architecture (#1078). It
brings the kernel in line with D3074: the id in every dot names one opening of a replica, drawn anew every time it is
opened and never used again.

| Item | What it is |
| --- | --- |
| `OpeningId` | The id in every dot, `DeviceId` before: 64 random bits the host draws at every opening (D3074) |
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

## Tests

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
