# E18.1 · Limits on what other devices send: kernel and document host

Task #1028 of the first P2P cut, built on #1059 (syncing steps, branch `e18-9-syncing-steps`), after D3163 (agreed by
the owner on 2026-12-18), D3162 and D3050. #1028's description is from before the wire was decided; D3163 is the
requirement, and its notes name what this task builds: "The kernel needs a way to drop waiting steps and lock entries
by id, and the document host to remember which connection brought which." It builds that, the limits of D3163 where a
step is made, and the fix #1059's review found: a step released from the causal buffer went back to the connection that
brought it. It proposes D3078 (the kernel's calls) and D3166 (the host's reading of D3163), undecided until the owner
agrees.

| Item | Where | What it is |
| --- | --- | --- |
| `SEALED_LIMIT`, `PARENTS_LIMIT`, `OverLimit` | `claudia_core::storage` | D3163's 4 MiB and 1,024, stated once; which limit is broken and by how much |
| `MakeError::Limit`, `UndoError::Limit`, `EndError::Limit`, `RecoverError::Limit` | `claudia_core::replication` | A step or lock entry over a limit is not made |
| `Replica::is_waiting`, `drop_waiting`, `is_lock_waiting`, `drop_waiting_locks` | `claudia_core::replication` | What waits in the causal buffer and the lock stream's buffer, dropped by id |
| `History::is_waiting`, `drop_waiting` | `claudia_core::replication` | The same on a history |
| `BufferShares`, `BUFFER_SHARE_STEPS`, `BUFFER_SHARE_BYTES` | `host::document_host::buffer_shares` | Who brought each waiting step, and each connection's buffer share (1,000 steps, 16 MiB) |
| `ConnectionEvent::AskAnew(Have)` | `host` | Send this have message again: steps the connection brought were dropped |
| `DocumentHost::detach_connection` | `host::document_host::connections` | Now drops the connection's buffer share and returns who is asked anew |
| wire's `SEALED_LIMIT` | `connection::wire` | The kernel's constant |

## How it works

- **Dropping by id** (D3078). The causal buffer is a list in `History`, the lock stream's another in `Locks`; each gets
  `is_waiting` and `drop_waiting(ids) -> usize`, and `Replica` passes them on (`Replicated` for the views, which do not
  change: waiting steps are in none). A step dropped was never stored or delivered, so the version vector lacks it and
  it is taken in as new when it comes again. The kernel keeps no bringer and no bytes.
- **Where a step is made** (D3163, D3078). `Replicated::next_step` checks the parents it chose before building the step;
  `Replica::store_and_deliver` seals once, checks the bytes, then appends the sealed step itself (it went through
  `StoreFirst::step`, which sealed again). `make_lock` checks parents and bytes of a lock entry the same way before it
  appends. Every made step goes through these: `create`, `make_on`, `merge`, `undo`, `redo`, a session's result; every
  made entry: `claim`, `release`. The error names the limit and the number: `Limit(OverLimit::Bytes(n))` or
  `Limit(OverLimit::Parents(n))`. `claudia-composes` maps `EndError::Limit` to `MakeError::Limit` in its typing, as it
  does the others.
- **Where a step is received.** `DocumentHost::receive` checks the parents with `OverLimit::check_parents` after
  unsealing, as #1059 did with a constant of its own; `connection` checks the bytes against the same constant. Unsealing
  checks nothing more, so that a replica opening its own store is never refused for a limit (Fable).
- **Buffer shares** (D3163, D3166). `DocumentHost::receive(from, sealed)` asks the kernel whether the step waited before
  it was taken in. Afterwards it forgets the delivered steps in `BufferShares`, and, if the step from a connection
  waits, keeps it: for its first bringer, one step and its sealed bytes as they came; for a later bringer, only a note.
  At 1,000 steps or 16 MiB the share is taken out of the record, its steps dropped from the kernel, and the connection
  and every attached one noted for a copy are sent `ConnectionEvent::AskAnew(have)`; the rest of the frame is taken in.
  `detach_connection` takes the share the same way, and `ConnectionChannels::detach` drops the connection's frames not
  taken in yet, so that nothing counts for a closed connection.
- **Asking anew.** `Exchange::pass_on` sends the have message of `AskAnew` at once, also after the other said caught up
  (D3162: "whenever an end wants to ask anew"). The other end's catch-up then sends everything lacking at once, the
  steps dropped among them, in the order stored, so they no longer wait.
- **Passing on** (D3162). `receive` keeps, for each delivered step, who brought it: the frame's connection for the step
  that came, the recorded first bringer and those noted for a copy for steps the buffer released.
  `to_connections_brought` gives each subscribed connection the delivered steps it did not bring, in the order
  delivered, and nothing if it brought them all. A connection asked anew on another's closing whose channel is full is
  dropped, as for steps (D3081).
  `to_connections(steps, from)`, which #1044 uses for steps a window makes, is that with one bringer for all.

## What the person sees

A step over a limit is refused where it would be made, so the edit fails: in the cut the window's edit is answered with
an error. Taiga #1044's build answers any `MakeError` it does not name with protocol 4's `not_found`; a shape that says
why is #1053's. A lock session whose result is over a limit cannot end, stays saved and blocks typing in the document
until then (D3125 finishes an ending first); refusing such typing before the session takes it is the domain's,
#1137. Dropping a buffer share is invisible: the steps come again through catch-up; the log says it at info.

## Assumptions

- **Lock entries** do not travel yet (#1060). The kernel's lock calls are built and tested; the host keeps shares of
  steps only. A lock entry waits on steps too, so a dropped share of steps can keep lock entries waiting longer; #1060
  counts lock entries in the same shares.
- **An honest peer fills no share.** It sends in the order its store keeps, so its steps wait only while what they
  follow comes over another connection. A peer that sends steps that never become ready refills its share each time it
  is asked anew; each ask costs it a full catch-up, and this end's work stays bounded by the share. Closing such a
  connection after some drops would change D3163 ("the connection stays") and is left to #1030.
- **A copy brought by another connection** counts for the first bringer only, and the other is noted: asked anew if the
  first bringer's share is dropped. A step from no connection (the tests' stand-in for typing) counts for none.
- **The record and the kernel agree** because every step enters and leaves the buffer through `receive`,
  `drop_waiting` or delivery, and the host does all three. After a store failure the kernel keeps ready steps in the
  buffer; they stay in the record too, and the document closes (D3093).
- **What counts toward 16 MiB** is the length of the sealed bytes as they came, the same on every device and known
  before unsealing, not the unsealed step's memory (D3166).
- **A refused lock entry** has taken a tick of the clock already; timestamps may skip, counters do not.
- `is_waiting` scans the buffer, inside a delivery loop that is already quadratic in the buffer: enough for shares of
  1,000 per connection; an index is for when it is measured (#1064).

## Tests

- `claudia-core/tests/limits/waiting.rs`: a waiting step dropped by id is gone and taken in when it comes again; one
  delivered or never here is not dropped; several at once; a waiting lock entry the same, with its step's dot told
  apart from the entry's.
- `claudia-core/tests/limits/making.rs`: a step after exactly 1,024 heads is made, after 1,025 not; a step of exactly
  4 MiB sealed is made, one byte more not, and the next step takes its counter, nothing stored; an undo and a claim
  after 1,025 heads; a claim over 4 MiB, the lock stream's counter without a gap; a session's result after 1,025 heads
  is not ended, stays saved, and recovering meets the same limit; the messages.
- `claudia-composes/tests/text/typing/limits.rs`: ending a typing session over the limit says so.
- `host::document_host::buffer_shares::tests`: a share is full at 1,000 steps and at 16 MiB, per connection; delivered
  steps count no more; taking a share takes only its own steps and names those that brought one again.
- `host::document_host::connections::tests::buffer_shares`: a released step goes to every connection but the one that
  brought it (the review's finding); a full share drops only that connection's steps, it is asked anew with a have of
  what was delivered, another connection's waiting step stays, and catch-up brings them all; 16 MiB of 3.5 MiB steps
  fills a share; a connection that closes drops what it brought and asks anew the one that brought it again; a step
  from no connection counts for none.
- `host::connections::tests`: a connection that closes leaves nothing waiting, its queued frames are not taken in, and
  the other that brought the step is sent `AskAnew`; one asked anew whose channel is full is dropped; a frame from a
  connection dropped for falling behind is not taken in, and its answer is dropped.
- `buffer_shares`: the share at exactly 16 MiB of sealed bytes through `receive` (one byte less is not full); a step
  from a connection detached counts in no share.
- `claudia-core/tests/limits/every_maker.rs`: a merge, a redo and a release after 1,025 heads.
- Also: a released step goes to none of the connections that brought it, copies included.
- `connection::exchange::tests::buffer_share`, against #1059's scripted other end: after both said caught up, 1,000
  live steps that wait fill the share, the end sends its have message, and catch-up of the lacking steps takes them
  all in.
- #1059's two- and three-device tests (`tests/syncing_steps.rs`) and the rest stay green.

## Mutation testing

`cargo mutants --in-diff` against `e18-9-syncing-steps`, as CI runs it (with `-j 4`). First run: 124 mutants, 2 missed
in the lock stream's dropping (the count tested only with nothing left waiting, `is_lock_waiting` only where true);
`only_the_lock_entries_named_are_dropped` catches both. After the review's fixes: 129 mutants, 2 missed, both caught
since by a test of their own: `BUFFER_SHARE_BYTES` written as `16 * 1024 + 1024` (every test counted from the
constant; `a_buffer_share_holds_1000_steps_or_16_mib` pins D3163's numbers), and `to_connections` returning nothing,
which no test called once `receive` used `to_connections_brought`. 12 time out: they make the host send nothing or
never fill a share, so an exchange test waits for a have that never comes. The tests notice them, and CI counts a
timeout without a survivor as passed. No exclusion was added.

## Bugs found

- #1059's: a step released from the causal buffer went to every connection but the one whose step freed it. So the
  connection that brought it got it back (harmless, ignored), and the one that sent the freeing step, which may lack
  the released one, did not get it live (it would through its next catch-up). Fixed (D3162). Small.
- My own, in tests: a claim and a step can share a dot, as the lock stream counts apart; the first test assumed not.
  Small: one wrong assertion, found by the test itself.
- Found in the independent review: a frame in flight from a connection dropped for falling behind (D3081) was still
  taken in, and its waiting steps counted for the detached connection for good, a slow leak a peer could repeat on
  every reconnect. Fixed: the thin task drops such a frame and its answer, and the document host counts nothing for a
  connection not attached. Medium.

## What could not be run

- The device harness with real programs was run only through `cargo test`'s own tests; no device sends steps that
  never become ready there, so the shares are tested headless only.
- The decoder is still not fuzzed (#1059's note).

## Not built here

- Lock entries in buffer shares and dropped with them (#1060, with the kernel's calls ready).
- Refusing typing in a lock session before its result is over a limit (the domain's, #1137).
- A protocol shape for "over limit" to the window (#1053).
- Closing a connection that refills its share again and again (#1030).
- Presence and previews limits of D3163 (#1061).
