# The keeper and the unlocked document (E18.9, step 2A)

The decisions are D3265, D3266 and D3267, the design `doc/notes/e18-9-keeper.md`. The first half separates what is kept from what is
delivered. The second takes the replica out of a locked document.

## Where it is

| What | Where |
| --- | --- |
| `Keeper`, `StepEnvelope`: what is kept, and what waits in memory for the one before it in its opening | `claudia-core/src/storage/keeper.rs` |
| `Undelivered`: what waits to be delivered, each under one thing it lacks | `claudia-core/src/replication/undelivered.rs` |
| Taking in a step or lock entry as it came | `Replica::receive_as_it_came`, `receive_lock_as_it_came` |
| From a keeper to a replica and back; a document only looked at | `Replica::unlock`, `into_keeper`, `to_read` |
| `Document`: locked or unlocked | `host/document_host/document.rs` |
| Unlocking, and what is judged then | `host/document_host/signing_in.rs` |
| Locking and closing, which end alike | `DocumentHost::lock`, `close` |
| Passing on what is kept, showing what is delivered | `host/document_host/connections.rs`, `lock_sync.rs` |
| When everybody is asked anew | `host/document_host/asking.rs` |
| Meetings still to be judged | `host/document_host/unjudged.rs`, `first_meeting.rs`, `program/met.rs` |
| The mark that a document is open, and its openings | `program/openings.rs` |

## Worth knowing

- **`StepEnvelope::read` is the only way the keeper learns of a step.** Today it unseals the step. In step 4 it reads what stands in the
  clear, and checks the opening's signature there.
- **A lock entry that comes is still unsealed while the document is locked**, only to refuse one that is none: kept, it would keep the
  document from ever being unlocked. Once entries are encrypted (step 4), one that doesn't open has to be passed over at the unlock instead
  (D3196).
- **One mechanism for opening and receiving.** `History::replay` and `Locks::replay` feed what they read to the code that takes in a step
  live. Lock entries that the floor counts are the exception: they had all been delivered when the store was pruned.
- **A kept step's content is read again from the store** when its turn comes. Only what just came is at hand.
- **After a failed write** the step waits in the keeper. It is tried again with the next step of its opening, though the document host
  closes the document before that (D3093).
- **The replica is there exactly while somebody is signed in.** `SignedIn` holds it, so nothing can read a locked document by mistake.
- **What a locked document keeps for later is worked out by the same code** that a meeting runs while somebody is signed in
  (`work_out_what_was_met`, `keep_who_also_wrote`). At the unlock only the kept meetings judge, not those going on, and each only what came
  since it was kept. Once everything is delivered they are forgotten, so nothing is judged twice.
- **A window's request names its window.** One whose window was let go is dropped (`HostTask::serve_window`): the document host lives on when
  somebody makes way, and would answer for whoever is signed in by then.
- **An empty document takes only the creating step its folder names first.** The locked document is known by its first step.
- **The last entries are written before the mark is taken off** as a document closes. The other way round, a crash in between would have
  the file taken for another copy (D3228).
- **A step from an apart time** stays as it was: what came while the document was locked is not kept as written beside an offline branch
  (D3207).
- **Requests that read the whole document** (signing in, the list, the debug fingerprint) take the whole task to a thread for blocking work.
  What comes meanwhile waits in the channels.

## Checked

- Properties: in any order of arrival, with restarts, a replica opened from the store has the same order, text, lock entries and waiting
  steps as the live one (`claudia-core/tests/kept_and_delivered.rs`). A document locked for any stretches is what it would be had it been read
  all along (`kept_unread.rs`). Other devices get the same from a locked document (`connections/tests/locked.rs`). Whoever comes back to a
  locked document finds the same text, notes and claims (`tests/offline/locked_at_times.rs`).
- 10,000 steps: opened locked in about 0.02 s, unlocked in less than 0.2 s with 32 meetings to judge (debug build).
