# E18.9 · Syncing locks between devices

Task #1060, Step 4 of `doc/notes/p2p-cut-plan.md`, on top of #1059 (syncing steps), #1028 (buffer shares), #1115 and
#1116 (a step built on a hidden step waits with it). Lock claims and releases travel between devices as a stream of
their own, outside the content history (P2P design decision 25), in catch-up and live; acknowledgements are keyed by a
replica id and passed on as they came (D3162); nothing is pruned (Q9). D3167 says the bodies and when each goes.

| Item | What it is |
| --- | --- |
| `Message::Locks`, `Message::Acknowledgement` (`connection::wire`) | Kinds 4 and 6 of peer protocol 0.1 (D3165, D3167) |
| `LockEntries`, `Acknowledgement` (`host::connections`) | What the document host and a connection hand each other |
| `DocumentHost::receive_locks`, `lock_catch_up`, `receive_acknowledgement` (`document_host/lock_sync.rs`) | Taking lock entries in, catch-up's entries and acknowledgements, passing on |
| `Acknowledgements` (`document_host/acknowledgements.rs`) | The acknowledgements kept, one per replica, and when this device's own is due |
| `DocumentFolder::replica` | The replica id, 8 random bytes kept in `replica.toml` |
| `Presences::others_told` (`document_host/presence.rs`) | The steps of other authors that waited behind this device's claim and were told as `OtherWaited` |

## How it works

- **Taking in.** A locks message is unsealed whole, or refused as malformed; each entry goes through the kernel's
  `receive_lock`. What it delivers goes on to every subscribed connection but the sender; entries that waited and are
  delivered now, by an entry or by a step, go to every connection. The finishing step settles as for a step: a live
  session whose claim lost ends at once, its result waits (D3062, D3102).
- **Catch-up.** After the last part of steps, `lock_catch_up` gives the entries the other's have lacks, in parts of at
  most `PART_BYTES`, and every acknowledgement kept; the connection sends them before caught up. The have's lock
  vector is the kernel's `acknowledged().locks`.
- **Live.** `made_to_connections` sends what the device made in runs, steps and lock entries in the order made, so a
  claim always reaches the other end before a step made after it.
- **Acknowledgements.** Own one after the other's caught up and after a release delivered, at most every 5 s
  (`tick` sends one that is due; the deadline counts it). One per replica is kept, at most 1,024 replicas: one that
  holds the kept one replaces it and goes on as it came; any other is dropped.
- **Buffer shares.** A lock entry that waits counts in the bringer's share as a step does, by its sealed bytes, once
  however often a frame repeats it; a full share drops its steps and its entries (`drop_waiting_locks`) and asks anew
  (D3166). The record keys each by `Waiting::Step` or `Waiting::Lock`, as the two are numbered apart and can share a
  dot.
- **Limits.** An entry with more parents than `PARENTS_LIMIT` makes its frame "limit", as for steps.
- **The winner is told.** After every command, each step of another author whose pending state is `After` a claim of
  this opening is told once to every window as `OtherWaited`. Every start opens with a fresh opening, so a claim of
  this opening is of this run; a step that arrives after the release, as the loser's result can, is told as well.

## Assumptions

- The replica id is drawn once per document folder, so a copied folder shares it with its original; the cut does not
  copy folders between devices.
- `author_name` in `OtherWaited` is `None` until presence travels (#1061).
- `MainFingerprint::pending` lists `Pending::After` steps too, so the tests compare mains and text, not an empty
  pending list.

## Bugs found

The code review found five, all fixed with a test each: a waiting step and a waiting entry of the same dot overwrote
each other in the buffer-share record, and dropping one share dropped the other's entry; catch-up put every entry in one
frame, which a long history would push past the frame limit; entries' parents were not limited; acknowledgements of one
replica that did not hold each other, or of ever new replicas, were all kept and passed on; an entry repeated in one
frame counted twice in the share.

## Tests

- `tests/syncing/locks.rs`, two devices over sockets: the must-not-break test (a part held on one device is refused on
  the other until the release), a step made without the claim waits on both and shows on both at the release with the
  claimant's window told, a lost lock across devices (whichever wins, the loser's result waits and the winner's other
  window is told), a device killed during a lock session recovers and its release reaches the other (#1045's comment),
  and a device that joins later gets every step, both entries and the acknowledgement of each device.
  The syncing tests now share one test crate, `tests/syncing`, so that the device helpers are used by every test.
- `document_host/lock_sync/tests.rs`: a claim holds and passes on, an entry waits for its steps, malformed bytes are
  refused, catch-up, the throttle of the own acknowledgement, passing on one that says more, and entries filling and
  leaving a buffer share.
- `tests/lock_sessions/other_waited.rs`: the winner's windows are told once, a step that did not wait is not, and one
  that came after the release is.
- `connection::wire`'s tests pin the bytes of kinds 4 and 6.

## Mutants

`cargo mutants -p claudia-server --in-diff` over the task's diff: 134 mutants, 95 caught, 9 timeouts (a connection that
hangs, which the tests see as a failure), 25 unviable, 5 missed. Each missed one now has a test: a lock entry of exactly
the sealed limit is read and one byte more is refused (two), lock entries from a connection let go are not taken in,
and catch-up's parts are as full as the next entry lets them be (two). The two tests that fail as root here
(`a_settings_file_the_program_may_not_read…`, `a_document_whose_failed_create…`) were skipped for the run.

## Not built here

- #1045's end-to-end test on real programs still shows the release on the recovering device only; the release on the
  other device is shown headless (`tests/syncing/locks.rs`), as new end-to-end tests are TypeScript (the owner, 2026-12-20) and that
  test is Python. A TypeScript one can follow on #1057's harness once it is merged.
- Presence and previews between devices, and the author's name in `OtherWaited`, are #1061.
